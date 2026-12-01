use std::rc::Rc;
use crate::{
	ast::{Type, TypeKind, span::Spanned},
	eval::{Value, FromValue, Span, Result, TypeError, nospan},
};
use super::frame::Frame;

#[derive(Debug, Clone, PartialEq)]
pub struct Spline(pub Vec<[f32; 3]>);

impl<'t> FromValue<'t> for std::rc::Rc<Spline> {
	fn expected_type() -> Type<'t> {
		Type {
			kind: TypeKind::Spline,
			alias: None,
		}
	}
	fn from_value(value: &Value<'t>, span: Span) -> Result<'t, Self> {
		match value {
			Value::Spline(spline) => Ok(Rc::clone(spline)),
			other => Err(TypeError::Mismatch {
				expected: nospan(Self::expected_type()),
				actual: Spanned::new(other.type_of(), span)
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
