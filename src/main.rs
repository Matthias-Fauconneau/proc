#![feature(iterator_try_collect, clone_from_ref, deref_patterns)]
use std::{
	env,
	fs::{File, read_to_string},
	io::{self, Read},
	path::{Path, PathBuf},
	process::ExitCode,
};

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
		},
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

mod ast;
mod parser;
mod eval;
use parser::{Parser, EmitParseError};
use eval::{Value, FromValue, extract, Span, EvalError, Environment, builtins};

#[derive(Debug, Clone, PartialEq)]
pub struct Frame {
	pub position: [f32; 3],
	pub tangent: [f32; 3],  // +Y local axis
	pub normal: [f32; 3],   // +X local axis
	pub binormal: [f32; 3], // +Z local axis (derived: tangent x normal)
	pub scale: [f32; 3],    // [sx, sy, sz]
}

impl<'t> FromValue<'t> for Frame {
	fn from_value(val: &Value<'t>, span: Span) -> Result<Self, EvalError<'t>> {
		match val {
			Value::Record(fields) => Ok(Self {
				position: extract(fields, "position", span)?,
				tangent: extract(fields, "tangent", span)?,
				normal: extract(fields, "normal", span)?,
				binormal: extract(fields, "binormal", span)?,
				scale: extract(fields, "scale", span)?,
			}),
			other => Err(EvalError::TypeMismatch {
				expected: "tuple { position, tangent, normal, binormal }",
				found: other.type_name(),
				span,
			}),
		}
	}
}

impl Frame {
	/// Derives an orthonormal reference basis given a position and tangent direction
	pub fn from_tangent(position: [f32; 3], tangent: [f32; 3], scale: [f32; 3]) -> Self {
		// Reference up vector for parallel transport / rotation minimization
		let ref_up = if tangent[0].abs() < 0.9 { [1., 0., 0.] } else { [0., 0., 1.] };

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

		Self {
			position,
			tangent,
			normal,
			binormal,
			scale,
		}
	}

	/// Converts the geometric frame into an affine transform mapping (0,0,0) -> position
	pub fn to_mat4(&self) -> Mat4 {
		let (p, t, n, b, s) = (self.position, self.tangent, self.normal, self.binormal, self.scale);
		Mat4([
			n[0] * s[0],
			t[0] * s[1],
			b[0] * s[2],
			p[0],
			n[1] * s[0],
			t[1] * s[1],
			b[1] * s[2],
			p[1],
			n[2] * s[0],
			t[2] * s[1],
			b[2] * s[2],
			p[2],
			0.,
			0.,
			0.,
			1.,
		])
	}
}

#[derive(Debug, Clone, Copy)]
pub struct Mat4(pub [f32; 16]);

impl Mat4 {
	pub fn identity() -> Self { Self([1., 0., 0., 0., 0., 1., 0., 0., 0., 0., 1., 0., 0., 0., 0., 1.]) }

	pub fn mul(&self, rhs: &Self) -> Self {
		let mut out = [0.; 16];
		for r in 0..4 {
			for c in 0..4 {
				let mut sum = 0.;
				for k in 0..4 {
					sum += self.0[r * 4 + k] * rhs.0[k * 4 + c];
				}
				out[r * 4 + c] = sum;
			}
		}
		Self(out)
	}

	pub fn scaling(s: f32) -> Self { Self([s, 0., 0., 0., 0., s, 0., 0., 0., 0., s, 0., 0., 0., 0., 1.]) }

	pub fn rot_x(angle: f32) -> Self {
		let (s, c) = (angle.sin(), angle.cos());
		Self([1., 0., 0., 0., 0., c, -s, 0., 0., s, c, 0., 0., 0., 0., 1.])
	}

	pub fn rot_z(angle: f32) -> Self {
		let (s, c) = (angle.sin(), angle.cos());
		Self([c, -s, 0., 0., s, c, 0., 0., 0., 0., 1., 0., 0., 0., 0., 1.])
	}

	/// Origin + local basis (normal as X, tangent as Y, binormal as Z)
	pub fn from_frame(origin: [f32; 3], normal: [f32; 3], tangent: [f32; 3], binormal: [f32; 3]) -> Self {
		Self([
			normal[0],
			tangent[0],
			binormal[0],
			origin[0],
			normal[1],
			tangent[1],
			binormal[1],
			origin[1],
			normal[2],
			tangent[2],
			binormal[2],
			origin[2],
			0.,
			0.,
			0.,
			1.,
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

use std::rc::Rc;

use crate::eval::EvaluatedArg;
#[derive(Debug, Clone, PartialEq)]
pub struct Spline(Vec<[f32; 3]>);

impl<'t> FromValue<'t> for std::rc::Rc<Spline> {
	fn from_value(val: &Value, span: Span) -> Result<Self, EvalError<'t>> {
		match val {
			Value::Spline(spline) => Ok(Rc::clone(spline)),
			other => Err(EvalError::TypeMismatch {
				expected: "spline",
				found: other.type_name(),
				span,
			}),
		}
	}
}

impl Spline {
	/// Evaluates exact position and unit tangent at normalized parameter t in [0.0, 1.0]
	pub fn eval(&self, t: f32) -> ([f32; 3], [f32; 3]) {
		let n = self.0.len();
		if n == 0 {
			return ([0., 0., 0.], [0., 1., 0.]);
		}
		if n == 1 {
			return (self.0[0], [0., 1., 0.]);
		}
		if n == 2 {
			let p0 = self.0[0];
			let p1 = self.0[1];
			let dir = [p1[0] - p0[0], p1[1] - p0[1], p1[2] - p0[2]];
			let len = (dir[0] * dir[0] + dir[1] * dir[1] + dir[2] * dir[2]).sqrt().max(1e-8);
			let pos = [p0[0] + t * dir[0], p0[1] + t * dir[1], p0[2] + t * dir[2]];
			return (pos, [dir[0] / len, dir[1] / len, dir[2] / len]);
		}

		let num_segments = n - 1;
		let t_clamped = t.clamp(0., 1.);
		let scaled_t = t_clamped * (num_segments as f32);
		let seg_idx = (scaled_t.floor() as usize).min(num_segments - 1);
		let u = scaled_t - (seg_idx as f32);

		// 4-point window with ghost-point extrapolation at endpoints
		let p1 = self.0[seg_idx];
		let p2 = self.0[seg_idx + 1];
		let p0 = if seg_idx == 0 {
			[2. * p1[0] - p2[0], 2. * p1[1] - p2[1], 2. * p1[2] - p2[2]]
		} else {
			self.0[seg_idx - 1]
		};
		let p3 = if seg_idx + 2 < n {
			self.0[seg_idx + 2]
		} else {
			[2. * p2[0] - p1[0], 2. * p2[1] - p1[1], 2. * p2[2] - p1[2]]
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

		let t0 = 0.;
		let t1 = t0 + dt0;
		let t2 = t1 + dt1;
		let t3 = t2 + dt2;

		let eval_t = t1 + u * dt1;

		// Barry & Goldman pyramid evaluation for C1 centripetal curve
		let blend = |pa: [f32; 3], pb: [f32; 3], ta: f32, tb: f32, curr_t: f32| -> [f32; 3] {
			let f = (curr_t - ta) / (tb - ta);
			[
				(1. - f) * pa[0] + f * pb[0],
				(1. - f) * pa[1] + f * pb[1],
				(1. - f) * pa[2] + f * pb[2],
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
			(a2[0] - a1[0]) / (t2 - t0) + (1. - (eval_t - t0) / (t2 - t0)) * da1[0] + ((eval_t - t0) / (t2 - t0)) * da2[0],
			(a2[1] - a1[1]) / (t2 - t0) + (1. - (eval_t - t0) / (t2 - t0)) * da1[1] + ((eval_t - t0) / (t2 - t0)) * da2[1],
			(a2[2] - a1[2]) / (t2 - t0) + (1. - (eval_t - t0) / (t2 - t0)) * da1[2] + ((eval_t - t0) / (t2 - t0)) * da2[2],
		];

		let db2 = [
			(a3[0] - a2[0]) / (t3 - t1) + (1. - (eval_t - t1) / (t3 - t1)) * da2[0] + ((eval_t - t1) / (t3 - t1)) * da3[0],
			(a3[1] - a2[1]) / (t3 - t1) + (1. - (eval_t - t1) / (t3 - t1)) * da2[1] + ((eval_t - t1) / (t3 - t1)) * da3[1],
			(a3[2] - a2[2]) / (t3 - t1) + (1. - (eval_t - t1) / (t3 - t1)) * da2[2] + ((eval_t - t1) / (t3 - t1)) * da3[2],
		];

		let d_pos = [
			(b2[0] - b1[0]) / (t2 - t1) + (1. - (eval_t - t1) / (t2 - t1)) * db1[0] + ((eval_t - t1) / (t2 - t1)) * db2[0],
			(b2[1] - b1[1]) / (t2 - t1) + (1. - (eval_t - t1) / (t2 - t1)) * db1[1] + ((eval_t - t1) / (t2 - t1)) * db2[1],
			(b2[2] - b1[2]) / (t2 - t1) + (1. - (eval_t - t1) / (t2 - t1)) * db1[2] + ((eval_t - t1) / (t2 - t1)) * db2[2],
		];

		let tan_len = (d_pos[0] * d_pos[0] + d_pos[1] * d_pos[1] + d_pos[2] * d_pos[2]).sqrt().max(1e-8);
		let tan = [d_pos[0] / tan_len, d_pos[1] / tan_len, d_pos[2] / tan_len];

		(pos, tan)
	}

	pub fn eval_frame(&self, t: f32) -> Frame {
		let (position, tangent) = self.eval(t);
		Frame::from_tangent(position, tangent, [1., 1., 1.])
	}
}

#[derive(Debug, Clone, PartialEq)]
pub struct Surface {
	pub positions: Vec<[f32; 3]>,
	pub colors: Vec<[f32; 3]>,
	pub indices: Vec<[u32; 3]>,
}

impl<'t> FromValue<'t> for std::rc::Rc<Surface> {
	fn from_value(val: &Value, span: Span) -> Result<Self, EvalError<'t>> {
		match val {
			Value::Surface(surface) => Ok(Rc::clone(surface)),
			other => Err(EvalError::TypeMismatch {
				expected: "surface",
				found: other.type_name(),
				span,
			}),
		}
	}
}

impl Surface {
	pub fn transformed(&self, mat: &Mat4) -> Self {
		Self {
			positions: self.positions.iter().map(|&p| mat.transform_point(p)).collect(),
			indices: self.indices.clone(),
			colors: self.colors.clone(),
		}
	}

	pub fn combine<'t>(surfaces: impl IntoIterator<Item = &'t Surface>) -> Self {
		let mut positions = Vec::new();
		let mut indices = Vec::new();
		let mut colors = Vec::new();

		for s in surfaces.into_iter() {
			let base_offset = positions.len() as u32;
			positions.extend_from_slice(&s.positions);
			colors.extend_from_slice(&s.colors);

			for tri in &s.indices {
				indices.push([tri[0] + base_offset, tri[1] + base_offset, tri[2] + base_offset]);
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

#[inline]
fn hash_coords(seed: u64, x: i64, y: i64, z: i64) -> f64 {
	// 64-bit primes for coordinate mixing
	const P1: u64 = 0x9e3779b97f4a7c15;
	const P2: u64 = 0xbf58476d1ce4e5b9;
	const P3: u64 = 0x94d049bb133111eb;
	const P4: u64 = 0xbf58476d1ce4e5b9;

	let mut h = seed.wrapping_mul(P1);
	h ^= (x as u64).wrapping_mul(P2);
	h = (h ^ (h >> 30)).wrapping_mul(P3);
	h ^= (y as u64).wrapping_mul(P4);
	h = (h ^ (h >> 27)).wrapping_mul(P1);
	h ^= (z as u64).wrapping_mul(P2);
	h = (h ^ (h >> 31)).wrapping_mul(P3);
	h ^= h >> 33;

	(h >> 11) as f64 / ((1u64 << 53) as f64) // [0.0, 1.0)
}

fn register_std_builtins<'e, 't: 'e>(env: &'e mut Environment<'t>) {
	use builtins::{
		register_core_builtins, register as simple_register, EvaluatedArg, register_with_named_args as register, Args,
		invoke_callable, extract,
	};

	register_core_builtins(env);

	// --- Spatial Hash ---
	simple_register(env, "rand", move |[seed, x, y, z]: [&EvaluatedArg<'t>; 4]| {
		Ok(Value::Float(
			hash_coords(seed.as_uint()?, x.as_int()?, y.as_int()?, z.as_int()?) as f32
		))
	});

	// --- Surface operations ---
	register(env, "place", &["model", "on"], |args: &mut Args| {
		Ok(Value::Surface(Rc::new(
			args.get::<Rc<Surface>>("model")?.transformed(&args.get::<Frame>("on")?.to_mat4()),
		)))
	});

	register(env, "spline", &["points"], |args: &mut Args| {
		Ok(Value::Spline(Rc::new(Spline(args.get("points")?))))
	});

	register(env, "eval_frame", &["spline", "t"], |args: &mut Args| {
		let f = args.get::<Rc<Spline>>("spline")?.eval_frame(args.get("t")?);
		let to_vec3 = |p: [f32; 3]| {
			Value::Record(vec![
				("x", Value::Float(p[0])),
				("y", Value::Float(p[1])),
				("z", Value::Float(p[2])),
			])
		};
		Ok(Value::Record(vec![
			("position", to_vec3(f.position)),
			("tangent", to_vec3(f.tangent)),
			("normal", to_vec3(f.normal)),
			("binormal", to_vec3(f.binormal)),
			("scale", to_vec3(f.scale)),
		]))
	});

	register(env, "combine", &["surfaces"], |args: &mut Args| {
		let combined = Surface::combine(args.get::<Vec<Rc<Surface>>>("surfaces")?.iter().map(|v| v.as_ref()));
		println!(
			"Combined sub-meshes into {} vertices, {} triangles",
			combined.positions.len(),
			combined.indices.len()
		);
		Ok(Value::Surface(Rc::new(combined)))
	});

	register(env, "gridmesh", &["res_u", "res_v", "eval_point"], |args: &mut Args| {
		let res_u = args.get_or("res_u", 4)?;
		let res_v = args.get_or("res_v", 4)?;
		let eval_point = args.get::<Value>("eval_point")?;
		let mut positions = Vec::new();
		let mut colors = Vec::new();
		let mut grid_idx = vec![vec![0u32; res_v + 1]; res_u + 1];

		let eps_sq = 1e-8;

		for i in 0..=res_u {
			let u = i as f32 / res_u as f32;
			let mut row_anchor: Option<(u32, [f32; 3])> = None;

			for j in 0..=res_v {
				let v = j as f32 / res_v as f32;
				let span = args.call_span;
				let p = invoke_callable(
					&eval_point,
					&[
						EvaluatedArg {
							name: Some("u"),
							value: Value::Float(u),
							span,
						},
						EvaluatedArg {
							name: Some("v"),
							value: Value::Float(v),
							span,
						},
					],
					span,
				)?;

				let Value::Record(ref p) = p else {
					return Err(EvalError::ReturnTypeMismatch {
						function_name: "eval_point",
						expected: "vertex".to_string(),
						found: p.type_name(),
						type_span: span,
						value_span: span,
					});
				};

				let position: [f32; 3] = extract(p, "position", span)?;

				// Detect collapsed edges (e.g. apex tip at u=1.0 or base at u=0.0)
				let mut deduplicated_id = None;
				if let Some((anchor_id, anchor_pt)) = row_anchor {
					let dx = position[0] - anchor_pt[0];
					let dy = position[1] - anchor_pt[1];
					let dz = position[2] - anchor_pt[2];
					if (dx * dx + dy * dy + dz * dz) < eps_sq {
						deduplicated_id = Some(anchor_id);
					}
				}

				let v_id = match deduplicated_id {
					Some(id) => id,
					None => {
						let new_id = positions.len() as u32;
						positions.push(position);
						colors.push(extract(p, "color", span)?);
						if row_anchor.is_none() {
							row_anchor = Some((new_id, position));
						}
						new_id
					},
				};

				grid_idx[i][j] = v_id;
			}
		}

		// 2. Triangulate cells using shortest-diagonal Delaunay split and fan collapse
		let mut indices: Vec<[u32; 3]> = Vec::new();

		for i in 0..res_u {
			for j in 0..res_v {
				let v00 = grid_idx[i][j];
				let v10 = grid_idx[i + 1][j];
				let v11 = grid_idx[i + 1][j + 1];
				let v01 = grid_idx[i][j + 1];

				// Case A: Tip collapsed (top edge is a single point)
				if v10 == v11 {
					if v00 != v10 && v01 != v10 && v00 != v01 {
						indices.push([v00, v10, v01]);
					}
					continue;
				}

				// Case B: Base collapsed (bottom edge is a single point)
				if v00 == v01 {
					if v00 != v10 && v00 != v11 && v10 != v11 {
						indices.push([v00, v10, v11]);
					}
					continue;
				}

				// Case C: Standard quad cell -> choose diagonal minimizing 3D chord length
				let p00 = positions[v00 as usize];
				let p10 = positions[v10 as usize];
				let p11 = positions[v11 as usize];
				let p01 = positions[v01 as usize];

				let dist_diag1_sq = {
					let dx = p00[0] - p11[0];
					let dy = p00[1] - p11[1];
					let dz = p00[2] - p11[2];
					dx * dx + dy * dy + dz * dz
				};

				let dist_diag2_sq = {
					let dx = p10[0] - p01[0];
					let dy = p10[1] - p01[1];
					let dz = p10[2] - p01[2];
					dx * dx + dy * dy + dz * dz
				};

				if dist_diag1_sq <= dist_diag2_sq {
					// Split (v00 -> v11): creates triangles (v00, v10, v11) and (v00, v11, v01)
					indices.push([v00, v10, v11]);
					indices.push([v00, v11, v01]);
				} else {
					// Split (v10 -> v01): creates triangles (v00, v10, v01) and (v10, v11, v01)
					indices.push([v00, v10, v01]);
					indices.push([v10, v11, v01]);
				}
			}
		}

		println!("GridMesh generated: {} vertices, {} triangles", positions.len(), indices.len());
		Ok(Value::Surface(Rc::new(Surface {
			positions,
			colors,
			indices,
		})))
	});
}

mod glb;

fn main() -> ExitCode {
	let args: Vec<String> = env::args().collect();
	if args.len() < 2 {
		eprintln!("Usage: {} <input.cad> [output.glb]", args[0]);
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
			name: Some("seed"),
			value: Value::Integer(42),
			span: program.span,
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
