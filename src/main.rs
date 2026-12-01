#![feature(iterator_try_collect, clone_from_ref, deref_patterns)]

mod text;
mod ast;
mod parser;
mod eval;
mod frame;
mod mat4; // glam?
mod spline;
mod surface;
mod builtins;
mod glb;

use std::{
	env,
	fs::read_to_string,
	path::{Path, PathBuf},
	process::ExitCode,
};
use text::is_text_file;
use parser::{Parser, EmitParseError};
use ast::span::Spanned;
use eval::{Value, Environment, EvaluatedArg};
use spline::Spline;
use surface::Surface;
use builtins::register_std_builtins;

fn main() -> ExitCode {
	let args: Vec<String> = env::args().collect();
	if args.len() < 2 {
		eprintln!("Usage: {} <input.ulam> [output.glb]", args[0]);
		return ExitCode::FAILURE;
	}

	let input_path = Path::new(&args[1]);
	let output_path = if args.len() >= 3 {
		PathBuf::from(&args[2])
	} else {
		input_path.with_extension("glb")
	};

	let source_id = input_path.to_string_lossy();
	match is_text_file(&input_path) {
		Ok(true) => {},
		Ok(false) => {
			eprintln!("Error: '{}' appears to be a binary file, expected UTF-8 text source.", source_id);
			return ExitCode::FAILURE;
		},
		Err(err) => {
			eprintln!("Error: Failed to read '{}': {}", source_id, err);
			return ExitCode::FAILURE;
		},
	}

	let source_code = match read_to_string(input_path) {
		Ok(code) => code,
		Err(err) => {
			eprintln!("Error: Failed to read '{}': {}", source_id, err);
			return ExitCode::FAILURE;
		},
	};

	let (program, parse_errors) = parser::parser().parse(&source_code).into_output_errors();

	if !parse_errors.is_empty() {
		for err in parse_errors {
			err.emit(&source_id, &source_code);
		}
		return ExitCode::FAILURE;
	}

	let Some(program) = program else { return ExitCode::FAILURE };
	let result = {
		let ref mut env = Environment::new_root();
		if let Err(err) = env.load_program(&program) {
			err.emit(&source_id, &source_code);
			return ExitCode::FAILURE;
		}
		register_std_builtins(env);
		match env.invoke_entry("main", program.span, &[EvaluatedArg {
			name: Some(Spanned::new("seed", program.span)),
			value: Spanned::new(Value::Integer(42), program.span),
			span: program.span
		}]) {
			Ok(val) => val,
			Err(err) => {
				err.emit(&source_id, &source_code);
				return ExitCode::FAILURE;
			},
		}
	};

	match result {
		eval::Value::Surface(s) => {
			let mesh = s.to_mesh_data();
			glb::export_glb(&output_path, &mesh).expect("Failed to write GLB");
			println!(
				"Exported surface mesh to '{}' ({} vertices, {} triangles)",
				output_path.display(),
				mesh.positions.len(),
				mesh.indices.len() / 3
			);
		},
		other => println!("Result: {}", other.type_name()),
	}

	ExitCode::SUCCESS
}
