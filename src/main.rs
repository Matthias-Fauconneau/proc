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
	path::PathBuf,
	process::ExitCode,
};
use text::{is_text_file, SourceMap};
use parser::{Parser, EmitParseError};
use ast::span::Spanned;
use eval::{Value, Environment, EvaluatedArg};
use spline::Spline;
use surface::Surface;
use builtins::register_std_builtins;

fn print_usage(program: &str) {
	eprintln!("Usage: {} <input.ulam>... [output.glb] [-o <output.glb>]", program);
}

#[derive(Debug, PartialEq, Eq)]
struct CliArgs {
	input_paths: Vec<PathBuf>,
	output_path: PathBuf,
}

fn parse_args<I>(args: I) -> Result<CliArgs, String>
where
	I: IntoIterator<Item = String>,
{
	let mut iter = args.into_iter();
	let _program = iter.next();

	let mut positional: Vec<PathBuf> = Vec::new();
	let mut explicit_output: Option<PathBuf> = None;

	while let Some(arg) = iter.next() {
		if arg == "-o" || arg == "--output" {
			let out = iter
				.next()
				.ok_or_else(|| format!("Error: '{}' requires an output file path.", arg))?;
			explicit_output = Some(PathBuf::from(out));
		} else if let Some(out) = arg.strip_prefix("--output=") {
			if out.is_empty() {
				return Err("Error: '--output=' requires an output file path.".to_string());
			}
			explicit_output = Some(PathBuf::from(out));
		} else {
			positional.push(PathBuf::from(arg));
		}
	}

	let output_path = if let Some(out) = explicit_output {
		out
	} else if positional.len() >= 2
		&& positional
			.last()
			.and_then(|p| p.extension())
			.is_some_and(|ext| ext.eq_ignore_ascii_case("glb"))
	{
		positional.pop().expect("checked len >= 2")
	} else if let Some(last_input) = positional.last() {
		last_input.with_extension("glb")
	} else {
		return Err("Error: No input files specified.".to_string());
	};

	if positional.is_empty() {
		return Err("Error: No input files specified.".to_string());
	}

	Ok(CliArgs {
		input_paths: positional,
		output_path,
	})
}

fn load_modules(paths: &[PathBuf]) -> Result<SourceMap, String> {
	let mut source_map = SourceMap::new();
	for path in paths {
		let display = path.to_string_lossy();
		match is_text_file(path) {
			Ok(true) => {},
			Ok(false) => {
				return Err(format!(
					"Error: '{}' appears to be a binary file, expected UTF-8 text source.",
					display
				));
			},
			Err(err) => {
				return Err(format!("Error: Failed to read '{}': {}", display, err));
			},
		}

		let code = read_to_string(path)
			.map_err(|err| format!("Error: Failed to read '{}': {}", display, err))?;

		source_map.push(display.into_owned(), code);
	}
	Ok(source_map)
}

fn main() -> ExitCode {
	let args: Vec<String> = env::args().collect();
	let program_name = args.first().map(String::as_str).unwrap_or("ulam");
	let CliArgs {
		input_paths,
		output_path,
	} = match parse_args(args.clone()) {
		Ok(parsed) => parsed,
		Err(err) => {
			eprintln!("{}", err);
			print_usage(program_name);
			return ExitCode::FAILURE;
		},
	};

	let source_map = match load_modules(&input_paths) {
		Ok(map) => map,
		Err(err) => {
			eprintln!("{}", err);
			return ExitCode::FAILURE;
		},
	};

	let (program, parse_errors) = parser::parser().parse(source_map.combined()).into_output_errors();

	if !parse_errors.is_empty() {
		for err in parse_errors {
			err.emit(&source_map);
		}
		return ExitCode::FAILURE;
	}

	let Some(program) = program else { return ExitCode::FAILURE };
	let result = {
		let ref mut env = Environment::new_root();
		if let Err(err) = env.load_program(&program) {
			err.emit(&source_map);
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
				err.emit(&source_map);
				return ExitCode::FAILURE;
			},
		}
	};

	match result {
		eval::Value::Surface(s) => {
			glb::export_surface_glb(&output_path, &s).expect("Failed to write GLB");
			println!(
				"Exported surface mesh to '{}' ({} vertices, {} triangles)",
				output_path.display(),
				s.vertex_count(),
				s.triangle_count()
			);
		},
		other => println!("Result: {}", other.type_name()),
	}

	ExitCode::SUCCESS
}

#[cfg(test)]
mod tests {
	use super::*;
	use std::fs;

	fn to_args(items: &[&str]) -> Vec<String> {
		items.iter().map(|s| (*s).to_string()).collect()
	}

	#[test]
	fn test_parse_args_single_input() {
		let parsed = parse_args(to_args(&["ulam", "scene.ulam"])).unwrap();
		assert_eq!(parsed.input_paths, vec![PathBuf::from("scene.ulam")]);
		assert_eq!(parsed.output_path, PathBuf::from("scene.glb"));
	}

	#[test]
	fn test_parse_args_single_input_and_output_glb() {
		let parsed = parse_args(to_args(&["ulam", "scene.ulam", "out.glb"])).unwrap();
		assert_eq!(parsed.input_paths, vec![PathBuf::from("scene.ulam")]);
		assert_eq!(parsed.output_path, PathBuf::from("out.glb"));
	}

	#[test]
	fn test_parse_args_multiple_inputs() {
		let parsed = parse_args(to_args(&["ulam", "lib.ulam", "helpers.ulam", "main.ulam"])).unwrap();
		assert_eq!(
			parsed.input_paths,
			vec![
				PathBuf::from("lib.ulam"),
				PathBuf::from("helpers.ulam"),
				PathBuf::from("main.ulam"),
			]
		);
		assert_eq!(parsed.output_path, PathBuf::from("main.glb"));
	}

	#[test]
	fn test_parse_args_multiple_inputs_and_trailing_glb() {
		let parsed = parse_args(to_args(&["ulam", "lib.ulam", "main.ulam", "custom.glb"])).unwrap();
		assert_eq!(
			parsed.input_paths,
			vec![PathBuf::from("lib.ulam"), PathBuf::from("main.ulam")]
		);
		assert_eq!(parsed.output_path, PathBuf::from("custom.glb"));
	}

	#[test]
	fn test_parse_args_output_flags() {
		let parsed = parse_args(to_args(&["ulam", "-o", "out.glb", "a.ulam", "b.ulam"])).unwrap();
		assert_eq!(
			parsed.input_paths,
			vec![PathBuf::from("a.ulam"), PathBuf::from("b.ulam")]
		);
		assert_eq!(parsed.output_path, PathBuf::from("out.glb"));

		let parsed_eq = parse_args(to_args(&["ulam", "a.ulam", "b.ulam", "--output=out2.glb"])).unwrap();
		assert_eq!(
			parsed_eq.input_paths,
			vec![PathBuf::from("a.ulam"), PathBuf::from("b.ulam")]
		);
		assert_eq!(parsed_eq.output_path, PathBuf::from("out2.glb"));
	}

	#[test]
	fn test_parse_args_errors() {
		assert!(parse_args(to_args(&["ulam"])).is_err());
		assert!(parse_args(to_args(&["ulam", "-o", "out.glb"])).is_err());
		assert!(parse_args(to_args(&["ulam", "a.ulam", "-o"])).is_err());
		assert!(parse_args(to_args(&["ulam", "--output=", "a.ulam"])).is_err());
	}

	#[test]
	fn test_load_modules_concatenates_with_newline_and_parses() {
		let dir = std::env::temp_dir().join("ulam_test_multi_module");
		fs::create_dir_all(&dir).unwrap();
		let mod1 = dir.join("mod1.ulam");
		let mod2 = dir.join("mod2.ulam");

		// Intentionally omit trailing newline and end with a comment
		fs::write(&mod1, "fn add_one(x: int) -> int = x + 1\n// end of mod1").unwrap();
		fs::write(&mod2, "fn main(seed: int) -> int = add_one(seed)").unwrap();

		let source_map = load_modules(&[mod1.clone(), mod2.clone()]).unwrap();
		assert_eq!(
			source_map.combined(),
			"fn add_one(x: int) -> int = x + 1\n// end of mod1\nfn main(seed: int) -> int = add_one(seed)"
		);

		let (program, errors) = parser::parser().parse(source_map.combined()).into_output_errors();
		assert!(errors.is_empty(), "Unexpected parse errors: {:?}", errors);
		let program = program.unwrap();

		let mut env = Environment::new_root();
		env.load_program(&program).unwrap();
		register_std_builtins(&mut env);
		let result = env
			.invoke_entry(
				"main",
				program.span,
				&[EvaluatedArg {
					name: Some(Spanned::new("seed", program.span)),
					value: Spanned::new(Value::Integer(41), program.span),
					span: program.span,
				}],
			)
			.unwrap();

		match result {
			Value::Integer(42) => {},
			other => panic!("Expected Integer(42), got {:?}", other),
		}

		let _ = fs::remove_file(&mod1);
		let _ = fs::remove_file(&mod2);
		let _ = fs::remove_dir(&dir);
	}
}
