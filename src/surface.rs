use std::rc::Rc;
use crate::{
	ast::{Type, TypeKind, span::Spanned},
	eval::{Value, FromValue, Span, Result, TypeError, nospan},
};
use super::mat4::Mat4;

#[derive(Debug, Clone, PartialEq)]
pub struct Surface {
	pub positions: Vec<[f32; 3]>,
	pub colors: Vec<[f32; 3]>,
	pub indices: Vec<[u32; 3]>,
}

impl<'t> FromValue<'t> for Rc<Surface> {
	fn expected_type() -> Type<'t> {
		Type {
			kind: TypeKind::Surface,
			alias: None,
		}
	}
	fn from_value(val: &Value<'t>, span: Span) -> Result<'t, Self> {
		match val {
			Value::Surface(surface) => Ok(Rc::clone(surface)),
			other => Err(TypeError::Mismatch {
				expected: nospan(Self::expected_type()),
				actual: Spanned::new(other.type_of(), span),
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
