use super::{EvalError, span::Span, Value, Result};

pub trait FromValue<'t>: Sized {
	fn from_value(value: &Value<'t>, span: Span) -> Result<'t, Self>;
}

impl<'t> FromValue<'t> for f32 {
	fn from_value(value: &Value<'t>, span: Span) -> Result<'t, Self> { value.as_float(span) }
}

impl<'t> FromValue<'t> for u64 {
	fn from_value(value: &Value<'t>, span: Span) -> Result<'t, Self> { value.as_int(span).map(|i| i as u64) }
}

impl<'t> FromValue<'t> for i64 {
	fn from_value(value: &Value<'t>, span: Span) -> Result<'t, Self> { value.as_int(span) }
}

impl<'t> FromValue<'t> for usize {
	fn from_value(value: &Value<'t>, span: Span) -> Result<'t, Self> {
		let i = value.as_int(span)?;
		if i < 0 {
			return Err(EvalError::TypeMismatch {
				expected: "non-negative int",
				found: "negative int",
				span,
			});
		}
		Ok(i as usize)
	}
}

impl<'t> FromValue<'t> for bool {
	fn from_value(value: &Value<'t>, span: Span) -> Result<'t, Self> { value.as_bool(span) }
}

impl<'t> FromValue<'t> for Value<'t> {
	fn from_value(value: &Value<'t>, _: Span) -> Result<'t, Self> { Ok(value.clone()) }
}

impl<'t, T: FromValue<'t>> FromValue<'t> for Vec<T> {
	fn from_value(value: &Value<'t>, span: Span) -> Result<'t, Self> {
		match value {
			Value::List(list) => list.iter().map(|e| T::from_value(e, span)).collect(),
			other => Err(EvalError::TypeMismatch {
				expected: "list",
				found: other.type_name(),
				span,
			}),
		}
	}
}

pub fn get<'a, 't>(fields: &'a Vec<(&'t str, Value<'t>)>, field_name: &str) -> Option<&'a Value<'t>> {
	fields.iter().find(|(k, _)| *k == field_name).map(|(_, v)| v)
}
pub fn extract<'t, T: FromValue<'t>>(fields: &Vec<(&'t str, Value<'t>)>, field_name: &'t str, span: Span) -> Result<'t, T> {
	T::from_value(
		get(fields, field_name).ok_or_else(|| {
			let available = fields.iter().map(|(k, _)| k).copied().collect::<Vec<_>>();
			EvalError::MissingField {
				field_name,
				similar: super::error::find_similar(field_name, &available),
				available,
				base_span: span,
				field_span: span,
			}
		})?,
		span,
	)
}

impl<'t> FromValue<'t> for [f32; 3] {
	fn from_value(value: &Value<'t>, span: Span) -> Result<'t, Self> {
		match value {
			Value::Record(vec) if ["x", "y", "z"].iter().all(|k| get(vec, k).is_some()) => {
				Ok([extract(vec, "x", span)?, extract(vec, "y", span)?, extract(vec, "z", span)?])
			},
			Value::Record(vec) if ["r", "g", "b"].iter().all(|k| get(vec, k).is_some()) => {
				Ok([extract(vec, "r", span)?, extract(vec, "g", span)?, extract(vec, "b", span)?])
			},
			other => Err(EvalError::TypeMismatch {
				expected: "tuple {{x, y, z}}|{{r, g, b}}",
				found: other.type_name(),
				span,
			}),
		}
	}
}
