#![feature(iterator_try_collect)]
use std::env;
use std::fs;
use std::process::ExitCode;

use ariadne::{Color, Label, Report, ReportKind, Source};
use chumsky::Parser;

/*#[derive(Debug, Clone, PartialEq)]
pub struct Spline {
    pub points: Vec<[f64; 3]>,
    pub degree: usize,
}*/

#[derive(Debug, Clone, PartialEq)]
pub struct Surface {
    pub vertices: Vec<[f64; 3]>,
    pub indices: Vec<[u32; 3]>,
}

/*#[derive(Debug, Clone, PartialEq)]
pub struct Volume {
    pub tag: String,
    pub children: Vec<Rc<VolumeData>>,
}*/

mod ast;
mod parser;
mod eval;
mod glb;

fn print_usage(program_name: &str) {
    eprintln!(
        "Usage: {program_name} <file.dsl>\n\n\
         Arguments:\n  \
           <file.dsl>    Path to the DSL source file to parse\n\n\
         Options:\n  \
           -h, --help    Print help information"
    );
}

fn main() -> ExitCode {
    let args: Vec<String> = env::args().collect();
    let program_name = args.first().map(|s| s.as_str()).unwrap_or("cad_dsl");

    let file_path = match args.get(1) {
        Some(arg) if arg == "-h" || arg == "--help" => {
            print_usage(program_name);
            return ExitCode::SUCCESS;
        }
        Some(path) => path,
        None => {
            print_usage(program_name);
            return ExitCode::from(2);
        }
    };

    let source_code = match fs::read_to_string(file_path) {
        Ok(content) => content,
        Err(err) => {
            eprintln!("Error reading file '{file_path}': {err}");
            return ExitCode::FAILURE;
        }
    };

    let parse_result = parser::parser().parse(source_code.as_str());

    if parse_result.has_errors() {
	        for err in parse_result.errors() {
	        let span = err.span().into_range();
	        let msg = err.to_string();

	        let mut report = Report::build(ReportKind::Error, (file_path.clone(), span.clone()))
	            .with_message("Syntax Error")
	            .with_label(
	                Label::new((file_path.clone(), span.clone()))
	                    .with_message(msg)
	                    .with_color(Color::Red),
	            );

            let expected: Vec<_> = err
                .expected()
                .map(|pat| format!("{pat}"))
                .collect();

            if !expected.is_empty() {
                report = report.with_note(format!("Expected one of: {}", expected.join(", ")));
            }

            report
                .finish()
                .eprint((file_path.clone(), Source::from(&source_code)))
                .unwrap();
        }

        return ExitCode::FAILURE;
    }

    /*if let Some(module) = parse_result.into_output() {
        println!("Successfully parsed {} function(s):\n", module.functions.len());
        for f in &module.functions {
            println!(
                "  fn {}({}) -> {:?}",
                f.name,
                f.parameters
                    .iter()
                    .map(|p| format!("{}: {:?}", p.name, p.ty.0))
                    .collect::<Vec<_>>()
                    .join(", "),
                f.return_type.0
            );
            println!("     statements: {}", f.body.0.statements.len());
        }
    }*/

    if let Some(module) = parse_result.into_output() {
        let interpreter = eval::Interpreter::new(module);

        // Call entry point `main()`
        match interpreter.invoke_callable(eval::Value::Function("main"), Vec::new()) {
            Ok(result) => {
                println!("\nExecution completed successfully:");
                
                match result {
                    eval::Value::Surface(s) => {
                        let mesh = s.to_mesh_data();
                        let out_path = std::path::Path::new(file_path).with_extension("glb");
                        glb::export_glb(&out_path, &mesh).expect("Failed to write GLB");
                        println!("Exported surface mesh to '{}' ({} vertices, {} triangles)", 
                            out_path.display(), mesh.positions.len(), mesh.indices.len() / 3);
                    }
                    other => println!("Result: {other:?}"),
                }
            }
            Err(err) => {
                eprintln!("\nRuntime Execution Error: {err}");
                return ExitCode::FAILURE;
            }
        }
    }

    ExitCode::SUCCESS
}
