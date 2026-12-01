#[derive(Debug, Clone, Copy)]
pub struct Mat4(pub [f32; 16]);

impl Mat4 {
	#[allow(unused)] pub fn identity() -> Self { Self([1., 0., 0., 0., 0., 1., 0., 0., 0., 0., 1., 0., 0., 0., 0., 1.]) }

	#[allow(unused)] pub fn mul(&self, rhs: &Self) -> Self {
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

	#[allow(unused)] pub fn scaling(s: f32) -> Self { Self([s, 0., 0., 0., 0., s, 0., 0., 0., 0., s, 0., 0., 0., 0., 1.]) }

	#[allow(unused)] pub fn rot_x(angle: f32) -> Self {
		let (s, c) = (angle.sin(), angle.cos());
		Self([1., 0., 0., 0., 0., c, -s, 0., 0., s, c, 0., 0., 0., 0., 1.])
	}

	#[allow(unused)] pub fn rot_z(angle: f32) -> Self {
		let (s, c) = (angle.sin(), angle.cos());
		Self([c, -s, 0., 0., s, c, 0., 0., 0., 0., 1., 0., 0., 0., 0., 1.])
	}

	/// Origin + local basis (normal as X, tangent as Y, binormal as Z)
	#[allow(unused)] pub fn from_frame(origin: [f32; 3], normal: [f32; 3], tangent: [f32; 3], binormal: [f32; 3]) -> Self {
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
