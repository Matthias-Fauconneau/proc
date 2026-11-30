use super::{
	Result,
	ast::{*, span::Span},
	EvaluatedArg, Rc, Environment, Spline, Surface, EvalError, args::get
};
use derive_more::Debug;
#[derive(Debug, Clone)]
pub enum Value<'t> {
	// --- Collections ---
	List(Vec<Value<'t>>),
	Record(Vec<(&'t str, Value<'t>)>),

	// --- First-Class Callables ---
	Function {
		name: Option<&'t str>,
		parameters: Vec<Parameter<'t>>,
		return_type: Option<Spanned<Type<'t>>>,
		body: Rc<Spanned<Expr<'t>>>,
		captured_env: Environment<'t>,
	},
	Builtin {
		name: &'t str,
		#[debug(skip)]
		//#[partial_eq(skip)]
		implementation: Rc<dyn Fn(&[EvaluatedArg<'t>], Span) -> Result<'t> +'t>,
	},

	// --- Scalar Primitives ---
	Bool(bool),
	Integer(i64),
	Float(f32),

	// --- Geometric Kernel Handles ---
	Spline(Rc</*CatmullRom*/ Spline>),
	Surface(Rc<Surface /*Mesh*/>),
	//Volume(Rc<Volume/*Mesh*/>),
}

impl<'t> Value<'t> {
	pub fn type_name(&self) -> &'static str {
		match self {
			Self::Integer(_) => "int",
			Self::Float(_) => "float",
			Self::Bool(_) => "bool",
			Self::List(_) => "list",
			Self::Record(_) => "Record",
			Self::Function { .. } => "fn",
			Self::Builtin { .. } => "builtin",
			Self::Spline(_) => "spline",
			Self::Surface(_) => "surface",
		}
	}

	/// Checks whether this runtime value satisfies the given static type contract.
	pub fn matches_type(&self, expected: &Type<'t>) -> bool {
		match (self, expected) {
			// Primitive exact matches
			(Value::Integer(_), Type::Integer) => true,
			(Value::Float(_), Type::Float) => true,
			// Cross-numeric promotion: an integer literal or value satisfies float contracts
			(Value::Integer(_), Type::Float) => true,
			(Value::Bool(_), Type::Bool) => true,

			// Homogeneous collections
			(Value::List(items), Type::List(elem_ty)) => items.iter().all(|item| item.matches_type(&elem_ty)),

			// Records: all expected fields must exist and match types structurally
			(Value::Record(fields), Type::Record(expected_fields)) => expected_fields
				.iter()
				.all(|(expected_name, exp_ty)| get(fields, expected_name).map(|val| val.matches_type(&exp_ty)).unwrap_or(false)),

			// Callables: functions and builtins satisfy the Function contract
			(Value::Function { .. } | Value::Builtin { .. }, Type::Function { .. }) => todo!(),

			// Everything else is a mismatch
			_ => false,
		}
	}

	/// Silently promotes integers to floats, returning an f64.
	pub fn as_float(&self, span: Span) -> Result<'t, f32> {
		match self {
			Self::Float(f) => Ok(*f),
			Self::Integer(i) => Ok(*i as f32),
			other => Err(EvalError::TypeMismatch {
				expected: "float",
				found: other.type_name(),
				span,
			}),
		}
	}

	pub fn as_int(&self, span: Span) -> Result<'t, i64> {
		match self {
			Value::Integer(i) => Ok(*i),
			Value::Float(f) => Ok(*f as i64),
			other => Err(EvalError::TypeMismatch {
				expected: "int",
				found: other.type_name(),
				span,
			}),
		}
	}

	pub fn as_uint(&self, span: Span) -> Result<'t, u64> { Ok(self.as_int(span)? as u64) }

	pub fn as_bool(&self, span: Span) -> Result<'t, bool> {
		match self {
			Value::Bool(b) => Ok(*b),
			other => Err(EvalError::TypeMismatch {
				expected: "bool",
				found: other.type_name(),
				span,
			}),
		}
	}
}

impl<'t> Value<'t> {
	/// Deep equality comparison supporting cross-numeric promotion.
	pub fn is_equal(&self, other: &Value<'t>) -> bool {
		match (self, other) {
			// Exact primitive matches
			(Value::Integer(a), Value::Integer(b)) => a == b,
			(Value::Float(a), Value::Float(b)) => a == b,
			(Value::Bool(a), Value::Bool(b)) => a == b,

			// Cross-numeric promotion: int vs float
			(Value::Integer(a), Value::Float(b)) => (*a as f32) == *b,
			(Value::Float(a), Value::Integer(b)) => *a == (*b as f32),

			// Recursive list equality
			(Value::List(a), Value::List(b)) => a.len() == b.len() && a.iter().zip(b.iter()).all(|(x, y)| x.is_equal(y)),

			// Record equality
			(Value::Record(a), Value::Record(b)) => {
				if a.len() != b.len() {
					return false;
				}
				a.iter().zip(b.iter()).all(|((k1, v1), (k2, v2))| k1 == k2 && v1.is_equal(v2))
			},

			// Callables: functions and builtins are not value-comparable unless same instance
			(Value::Function { name: n1, body: b1, .. }, Value::Function { name: n2, body: b2, .. }) => n1 == n2 && std::rc::Rc::ptr_eq(b1, b2), /*std::rc::Rc::ptr_eq(b1, b2)*/

			(Value::Builtin { name: n1, .. }, Value::Builtin { name: n2, .. }) => n1 == n2,

			// Incompatible types are never equal
			_ => false,
		}
	}
}
