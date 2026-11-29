#![feature(iterator_try_collect)]
use std::env;
use std::fs;
use std::process::ExitCode;

use std::fs::File;
use std::io::{self, Read};
use std::path::Path;

/// Inspects a byte slice for binary characteristics.
pub fn is_text_buffer(bytes: &[u8]) -> bool {
    // 1. Immediate rejection: presence of null bytes
    if bytes.contains(&0) {
        return false;
    }

    // 2. UTF-8 validation
    match std::str::from_utf8(bytes) {
        Ok(_) => true,
        Err(e) => {
            // If the only error is an incomplete sequence at the very end of our chunk,
            // it's still valid UTF-8 text cut off by buffer size.
            if e.valid_up_to() > 0 && e.error_len().is_none() {
                true
            } else {
                false
            }
        }
    }
}

/// Checks if a file appears to be plain UTF-8 text by inspecting the first chunk.
pub fn is_text_file<P: AsRef<Path>>(path: P) -> io::Result<bool> {
    let mut file = File::open(path)?;
    let mut buffer = [0u8; 4096];
    let bytes_read = file.read(&mut buffer)?;

    // An empty file can safely be considered text
    if bytes_read == 0 {
        return Ok(true);
    }

    Ok(is_text_buffer(&buffer[..bytes_read]))
}

use ariadne::{Color, Label, Report, ReportKind, Source};
use chumsky::Parser;

#[derive(Debug, Clone, PartialEq)]
pub struct Frame {
    pub position: [f32; 3],
    pub tangent: [f32; 3],  // +Y local axis
    pub normal: [f32; 3],   // +X local axis
    pub binormal: [f32; 3], // +Z local axis (derived: tangent x normal)
    pub scale: [f32; 3],    // [sx, sy, sz]
}

impl Frame {
	/// Derives an orthonormal reference basis given a position and tangent direction
	pub fn from_tangent(position : [f32; 3], tangent : [f32; 3], scale : [f32; 3]) -> Self {
	    // Reference up vector for parallel transport / rotation minimization
	    let ref_up = if tangent[0].abs() < 0.9 { [1.0, 0.0, 0.0] } else { [0.0, 0.0, 1.0] };

	    // binormal = normalize(tangent x ref_up)
	    let bx = tangent[1] * ref_up[2] - tangent[2] * ref_up[1];
	    let by = tangent[2] * ref_up[0] - tangent[0] * ref_up[2];
	    let bz = tangent[0] * ref_up[1] - tangent[1] * ref_up[0];
	    let b_len = (bx * bx + by * by + bz * bz).sqrt().max(1e-6);
	    let binormal = [bx / b_len, by / b_len, bz / b_len];

	    // normal = binormal x tangent
	    let normal = [
	        binormal[1] * tangent[2] - binormal[2] * tangent[1],
	        binormal[2] * tangent[0] - binormal[0] * tangent[2],
	        binormal[0] * tangent[1] - binormal[1] * tangent[0],
	    ];

	    Self{position, tangent, normal, binormal, scale}
	}

    /// Converts the geometric frame into an affine transform mapping (0,0,0) -> position
    pub fn to_mat4(&self) -> Mat4 {
        let (p, t, n, b, s) = (self.position, self.tangent, self.normal, self.binormal, self.scale);
        Mat4([
            n[0] * s[0], t[0] * s[1], b[0] * s[2], p[0],
            n[1] * s[0], t[1] * s[1], b[1] * s[2], p[1],
            n[2] * s[0], t[2] * s[1], b[2] * s[2], p[2],
            0.0,         0.0,         0.0,         1.0,
        ])
    }
}


#[derive(Debug, Clone, Copy)]
pub struct Mat4(pub [f32; 16]);

impl Mat4 {
    pub fn identity() -> Self {
        Self([
            1.0, 0.0, 0.0, 0.0,
            0.0, 1.0, 0.0, 0.0,
            0.0, 0.0, 1.0, 0.0,
            0.0, 0.0, 0.0, 1.0,
        ])
    }

    pub fn mul(&self, rhs: &Self) -> Self {
        let mut out = [0.0; 16];
        for r in 0..4 {
            for c in 0..4 {
                let mut sum = 0.0;
                for k in 0..4 {
                    sum += self.0[r * 4 + k] * rhs.0[k * 4 + c];
                }
                out[r * 4 + c] = sum;
            }
        }
        Self(out)
    }

    pub fn scaling(s: f32) -> Self {
        Self([
            s,   0.0, 0.0, 0.0,
            0.0, s,   0.0, 0.0,
            0.0, 0.0, s,   0.0,
            0.0, 0.0, 0.0, 1.0,
        ])
    }

    pub fn rot_x(angle: f32) -> Self {
        let (s, c) = (angle.sin(), angle.cos());
        Self([
            1.0, 0.0, 0.0, 0.0,
            0.0, c,   -s,  0.0,
            0.0, s,   c,   0.0,
            0.0, 0.0, 0.0, 1.0,
        ])
    }

    pub fn rot_z(angle: f32) -> Self {
        let (s, c) = (angle.sin(), angle.cos());
        Self([
            c,   -s,  0.0, 0.0,
            s,   c,   0.0, 0.0,
            0.0, 0.0, 1.0, 0.0,
            0.0, 0.0, 0.0, 1.0,
        ])
    }

    /// Origin + local basis (normal as X, tangent as Y, binormal as Z)
    pub fn from_frame(origin: [f32; 3], normal: [f32; 3], tangent: [f32; 3], binormal: [f32; 3]) -> Self {
        Self([
            normal[0], tangent[0], binormal[0], origin[0],
            normal[1], tangent[1], binormal[1], origin[1],
            normal[2], tangent[2], binormal[2], origin[2],
            0.0,       0.0,        0.0,         1.0,
        ])
    }

    pub fn transform_point(&self, p: [f32; 3]) -> [f32; 3] {
        [
            self.0[0] * p[0] + self.0[1] * p[1] + self.0[2] * p[2] + self.0[3],
            self.0[4] * p[0] + self.0[5] * p[1] + self.0[6] * p[2] + self.0[7],
            self.0[8] * p[0] + self.0[9] * p[1] + self.0[10] * p[2] + self.0[11],
        ]
    }
}

//    Mat4::from_frame(origin, normal, tangent, binormal)

#[derive(Debug, Clone, PartialEq)]
pub struct Spline(Vec<[f32; 3]>);

impl Spline {
	/// Evaluates exact position and unit tangent at normalized parameter t in [0.0, 1.0]
    pub fn eval(&self, t: f32) -> ([f32; 3], [f32; 3]) {
        let n = self.0.len();
        if n == 0 {
            return ([0.0, 0.0, 0.0], [0.0, 1.0, 0.0]);
        }
        if n == 1 {
            return (self.0[0], [0.0, 1.0, 0.0]);
        }
        if n == 2 {
            let p0 = self.0[0];
            let p1 = self.0[1];
            let dir = [p1[0] - p0[0], p1[1] - p0[1], p1[2] - p0[2]];
            let len = (dir[0] * dir[0] + dir[1] * dir[1] + dir[2] * dir[2]).sqrt().max(1e-8);
            let pos = [
                p0[0] + t * dir[0],
                p0[1] + t * dir[1],
                p0[2] + t * dir[2],
            ];
            return (pos, [dir[0] / len, dir[1] / len, dir[2] / len]);
        }

        let num_segments = n - 1;
        let t_clamped = t.clamp(0.0, 1.0);
        let scaled_t = t_clamped * (num_segments as f32);
        let seg_idx = (scaled_t.floor() as usize).min(num_segments - 1);
        let u = scaled_t - (seg_idx as f32);

        // 4-point window with ghost-point extrapolation at endpoints
        let p1 = self.0[seg_idx];
        let p2 = self.0[seg_idx + 1];
        let p0 = if seg_idx == 0 {
            [2.0 * p1[0] - p2[0], 2.0 * p1[1] - p2[1], 2.0 * p1[2] - p2[2]]
        } else {
            self.0[seg_idx - 1]
        };
        let p3 = if seg_idx + 2 < n {
            self.0[seg_idx + 2]
        } else {
            [2.0 * p2[0] - p1[0], 2.0 * p2[1] - p1[1], 2.0 * p2[2] - p1[2]]
        };

        // Centripetal knot intervals: dt = ||p_{i+1} - p_i||^0.5
        let dist_sq = |a: [f32; 3], b: [f32; 3]| -> f32 {
            let dx = b[0] - a[0];
            let dy = b[1] - a[1];
            let dz = b[2] - a[2];
            dx * dx + dy * dy + dz * dz
        };

        let alpha = 0.5; // Centripetal
        let dt0 = dist_sq(p0, p1).powf(alpha * 0.5).max(1e-4);
        let dt1 = dist_sq(p1, p2).powf(alpha * 0.5).max(1e-4);
        let dt2 = dist_sq(p2, p3).powf(alpha * 0.5).max(1e-4);

        let t0 = 0.0;
        let t1 = t0 + dt0;
        let t2 = t1 + dt1;
        let t3 = t2 + dt2;

        let eval_t = t1 + u * dt1;

        // Barry & Goldman pyramid evaluation for C1 centripetal curve
        let blend = |pa: [f32; 3], pb: [f32; 3], ta: f32, tb: f32, curr_t: f32| -> [f32; 3] {
            let f = (curr_t - ta) / (tb - ta);
            [
                (1.0 - f) * pa[0] + f * pb[0],
                (1.0 - f) * pa[1] + f * pb[1],
                (1.0 - f) * pa[2] + f * pb[2],
            ]
        };

        let a1 = blend(p0, p1, t0, t1, eval_t);
        let a2 = blend(p1, p2, t1, t2, eval_t);
        let a3 = blend(p2, p3, t2, t3, eval_t);

        let b1 = blend(a1, a2, t0, t2, eval_t);
        let b2 = blend(a2, a3, t1, t3, eval_t);

        let pos = blend(b1, b2, t1, t2, eval_t);

        // Exact analytical derivative of Barry & Goldman formulation
        let da1 = [
            (p1[0] - p0[0]) / (t1 - t0),
            (p1[1] - p0[1]) / (t1 - t0),
            (p1[2] - p0[2]) / (t1 - t0),
        ];
        let da2 = [
            (p2[0] - p1[0]) / (t2 - t1),
            (p2[1] - p1[1]) / (t2 - t1),
            (p2[2] - p1[2]) / (t2 - t1),
        ];
        let da3 = [
            (p3[0] - p2[0]) / (t3 - t2),
            (p3[1] - p2[1]) / (t3 - t2),
            (p3[2] - p2[2]) / (t3 - t2),
        ];

        let db1 = [
            (a2[0] - a1[0]) / (t2 - t0) + (1.0 - (eval_t - t0) / (t2 - t0)) * da1[0] + ((eval_t - t0) / (t2 - t0)) * da2[0],
            (a2[1] - a1[1]) / (t2 - t0) + (1.0 - (eval_t - t0) / (t2 - t0)) * da1[1] + ((eval_t - t0) / (t2 - t0)) * da2[1],
            (a2[2] - a1[2]) / (t2 - t0) + (1.0 - (eval_t - t0) / (t2 - t0)) * da1[2] + ((eval_t - t0) / (t2 - t0)) * da2[2],
        ];

        let db2 = [
            (a3[0] - a2[0]) / (t3 - t1) + (1.0 - (eval_t - t1) / (t3 - t1)) * da2[0] + ((eval_t - t1) / (t3 - t1)) * da3[0],
            (a3[1] - a2[1]) / (t3 - t1) + (1.0 - (eval_t - t1) / (t3 - t1)) * da2[1] + ((eval_t - t1) / (t3 - t1)) * da3[1],
            (a3[2] - a2[2]) / (t3 - t1) + (1.0 - (eval_t - t1) / (t3 - t1)) * da2[2] + ((eval_t - t1) / (t3 - t1)) * da3[2],
        ];

        let d_pos = [
            (b2[0] - b1[0]) / (t2 - t1) + (1.0 - (eval_t - t1) / (t2 - t1)) * db1[0] + ((eval_t - t1) / (t2 - t1)) * db2[0],
            (b2[1] - b1[1]) / (t2 - t1) + (1.0 - (eval_t - t1) / (t2 - t1)) * db1[1] + ((eval_t - t1) / (t2 - t1)) * db2[1],
            (b2[2] - b1[2]) / (t2 - t1) + (1.0 - (eval_t - t1) / (t2 - t1)) * db1[2] + ((eval_t - t1) / (t2 - t1)) * db2[2],
        ];

        let tan_len = (d_pos[0] * d_pos[0] + d_pos[1] * d_pos[1] + d_pos[2] * d_pos[2]).sqrt().max(1e-8);
        let tan = [d_pos[0] / tan_len, d_pos[1] / tan_len, d_pos[2] / tan_len];

        (pos, tan)
    }

    pub fn eval_frame(&self, t: f32) -> Frame {
        let (position, tangent) = self.eval(t);
        Frame::from_tangent(position, tangent, [1.0, 1.0, 1.0])
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Surface {
    pub positions: Vec<[f32; 3]>,
    pub colors: Vec<[f32; 3]>,
    pub indices: Vec<[u32; 3]>,
}

impl Surface {
    pub fn transformed(&self, mat: &Mat4) -> Self {
        Self {
            positions: self.positions.iter().map(|&p| mat.transform_point(p)).collect(),
            indices: self.indices.clone(),
            colors: self.colors.clone(),
        }
    }

    pub fn combine<'t>(surfaces: impl IntoIterator<Item=&'t Surface>) -> Self {
        let mut positions = Vec::new();
        let mut indices = Vec::new();
        let mut colors = Vec::new();

        for s in surfaces.into_iter() {
            let base_offset = positions.len() as u32;
            positions.extend_from_slice(&s.positions);
            colors.extend_from_slice(&s.colors);

            for tri in &s.indices {
                indices.push([
                    tri[0] + base_offset,
                    tri[1] + base_offset,
                    tri[2] + base_offset,
                ]);
            }
        }

        Self {
            positions,
            indices,
            colors,
        }
    }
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

    match is_text_file(&file_path) {
        Ok(true) => {}
        Ok(false) => {
            eprintln!(
                "Error: '{}' appears to be a binary file, expected UTF-8 text source.",
                file_path
            );
            return ExitCode::FAILURE;
        }
        Err(err) => {
            eprintln!("Error reading '{}': {}", file_path, err);
            return ExitCode::FAILURE;
        }
    }

    let source_code = match fs::read_to_string(file_path) {
        Ok(content) => content,
        Err(err) => {
            eprintln!("Error reading file '{file_path}': {err}");
            return ExitCode::FAILURE;
        }
    };

    let parse_result = parser::parser().parse(source_code.as_str());

    if parse_result.has_errors() {
    	println!("Parse has errors");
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

    let Some(module) = parse_result.into_output() else { println!("No parse output"); return ExitCode::FAILURE; };

    println!("Successfully parsed {} function(s):\n", module.functions.len());
    for f in &module.functions {
        println!(
            "  fn {}({}) -> {:?}",// {{ {:?} }}",
            f.name,
            f.parameters
                .iter()
                .map(|p| format!("{}: {:?}", p.name, p.ty.0))
                .collect::<Vec<_>>()
                .join(", "),
            f.return_type.0,
            //f.body.0,
        );
    }

    let interpreter = eval::Interpreter::new(module);

    // Call entry point `main()`
    match interpreter.invoke_callable(eval::Value::Function("main"), vec![(Some("seed"),eval::Value::Integer(0))]) {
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

    ExitCode::SUCCESS
}
