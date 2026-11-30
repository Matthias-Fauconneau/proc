use ariadne::{Color, Label, Report, ReportKind, Source, Fmt};
use super::{span::Span, UnaryOp, BinaryOp, Value};

pub(crate) type Result<'t, T = Value<'t>> = std::result::Result<T, EvalError<'t>>;

/// Finds the most similar candidate identifier within an acceptable Levenshtein distance threshold.
/// Returns `None` if no candidate meets the threshold.
pub fn find_similar<'t>(target: &str, candidates: &[&'t str]) -> Option<&'t str> {
	// Threshold scales with word length so short typos aren't over-matched:
	let max_distance = match target.len() {
		0..=2 => 1,
		3..=5 => 2,
		_ => 3,
	};

	candidates
		.into_iter()
		.map(|&c| (c, strsim::levenshtein(target, c.as_ref())))
		.filter(|&(_, dist)| dist <= max_distance)
		.min_by_key(|&(_, dist)| dist)
		.map(|(c, _)| c)
}

#[derive(Debug, Clone)]
pub enum EvalError<'t> {
	// --- Scoping & Identifiers ---
	UnboundVariable {
		name: &'t str,
		available: Vec<&'t str>,
		similar: Option<&'t str>,
		span: Span,
	},

	// --- Callable & Argument Binding ---
	NotCallable {
		found: &'t str,
		callee_span: Span, // The specific expression evaluated as non-callable (e.g. `42`)
		call_span: Span,   // The full call expression (e.g. `42(1, 2)`)
	},
	MissingRequiredArgument {
		function_name: &'t str,
		parameter_name: &'t str,
		span: Span,
	},
	UnexpectedNamedArgument {
		function_name: &'t str,
		argument_name: &'t str,
		available: Vec<&'t str>,
		span: Span,
		similar: Option<&'t str>,
	},
	DuplicateArgument {
		parameter_name: &'t str,
		first_span: Span,
		duplicate_span: Span,
	},
	WrongNumberOfArguments {
		function_name: &'t str,
		expected_min: usize,
		expected_max: Option<usize>, // None indicates variadic / unbounded
		given: usize,
		span: Span,
	},
	ReturnTypeMismatch {
		function_name: &'t str,
		expected: String,
		found: &'static str,
		type_span: Span,
		value_span: Span,
	},

	// --- Operators ---
	InvalidUnaryOperand {
		op: UnaryOp,
		found: &'static str,
		expected: &'static str,
		span: Span,         // Full unary expression span: `-x`
		operand_span: Span, // Target operand span: `x`
	},
	InvalidBinaryOperand {
		op: BinaryOp,
		lhs_type: &'static str,
		rhs_type: &'static str,
		lhs_span: Span,
		rhs_span: Span,
	},

	// --- Typing & Coercion ---
	UnknownType {
		name: &'t str,
		#[allow(unused)] available: Vec<&'t str>,
		similar: Option<&'t str>,
		span: Span,
	},
	DuplicateTypeAlias {
		name: &'t str,
		first_span: Span,
		duplicate_span: Span,
	},
	CyclicTypeAlias {
		name: &'t str,
		#[allow(unused)] cycle_path: Vec<(&'t str, Span)>,
		span: Span,
	},
	TypeMismatch {
		expected: &'t str,
		found: &'t str,
		span: Span,
	},

	// --- Record & List Access ---
	MissingField {
		field_name: &'t str,
		available: Vec<&'t str>,
		similar: Option<&'t str>,
		base_span: Span,
		field_span: Span,
	},
	CannotAccessField {
		base_type: &'t str,
		field_name: &'t str,
		base_span: Span,
		field_span: Span,
	},
	CannotIndex {
		base_type: &'static str,
		base_span: Span,
		index_span: Span,
	},
	IndexOutOfBounds {
		index: i64,
		len: usize,
		span: Span,
	},
	/*// --- Math ---
	DivisionByZero {
		span: Span,
	},
	// --- Geometry ---
	DegenerateSpline {
		point_count: usize,
		span: Span,
	},*/
}

impl<'t> EvalError<'t> {
	pub fn emit(&self, source_id: &str, source_code: &str) {
		match self {
			EvalError::UnknownType {
				name,
				available: _,
				similar,
				span,
			} => {
				let range: std::ops::Range<usize> = (*span).into();

				let mut report = Report::build(ReportKind::Error, (source_id, range.clone()))
					.with_code("E0116")
					.with_message(format!("Cannot find type `{}` in this scope", name.fg(Color::Red)))
					.with_label(Label::new((source_id, range)).with_message("type not found").with_color(Color::Red));

				if let Some(suggestion) = similar {
					report = report.with_help(format!(
						"A type alias with a similar name exists: `{}`",
						suggestion.fg(Color::Yellow)
					));
				}

				report.finish().eprint((source_id, Source::from(source_code))).unwrap();
			},
			EvalError::DuplicateTypeAlias {
				name,
				first_span,
				duplicate_span,
			} => {
				let first_range: std::ops::Range<usize> = (*first_span).into();
				let dup_range: std::ops::Range<usize> = (*duplicate_span).into();

				Report::build(ReportKind::Error, (source_id, dup_range.clone()))
					.with_code("E0118")
					.with_message(format!("Type alias `{}` is defined multiple times", name.fg(Color::Red)))
					.with_label(
						Label::new((source_id, first_range))
							.with_message("first definition of type alias `{name}` here")
							.with_color(Color::Blue),
					)
					.with_label(
						Label::new((source_id, dup_range))
							.with_message(format!("`{name}` re-defined here"))
							.with_color(Color::Red),
					)
					.with_help("Type alias names must be unique within the same module/scope.")
					.finish()
					.eprint((source_id, Source::from(source_code)))
					.unwrap();
			},
			
			Self::CyclicTypeAlias { name, span, .. } => {
				let range: std::ops::Range<usize> = (*span).into();

				Report::build(ReportKind::Error, (source_id, range.clone()))
					.with_code("E0117")
					.with_message(format!("Cyclic dependency detected in type alias `{}`", name.fg(Color::Red)))
					.with_label(
						Label::new((source_id, range))
							.with_message("cyclic reference occurs here")
							.with_color(Color::Red),
					)
					.with_help("Type aliases cannot directly or indirectly reference themselves without an indirection.")
					.finish()
					.eprint((source_id, Source::from(source_code)))
					.unwrap();
			},

			Self::UnboundVariable {
				name,
				available,
				similar,
				span,
			} => {
				let span_range: std::ops::Range<usize> = (*span).into();

				let mut report = Report::build(ReportKind::Error, (source_id, span_range.clone()))
					.with_code("E0101")
					.with_message(format!("Cannot find value `{}` in this scope", name.fg(Color::Red)))
					.with_label(
						Label::new((source_id, span_range))
							.with_message("not found in this scope")
							.with_color(Color::Red),
					);

				if let Some(suggestion) = similar {
					report = report.with_help(format!(
						"A local binding with a similar name exists: `{}`",
						suggestion.fg(Color::Yellow)
					));
				} else if !available.is_empty() && available.len() <= 6 {
					report = report.with_note(format!(
						"Available identifiers in this scope: {}",
						available.join(", ").as_str().fg(Color::Cyan)
					));
				}

				report.finish().eprint((source_id, Source::from(source_code))).unwrap();
			},

			Self::NotCallable {
				found,
				callee_span,
				call_span,
			} => {
				let call_range: std::ops::Range<usize> = (*call_span).into();
				let callee_range: std::ops::Range<usize> = (*callee_span).into();

				let article = match found.chars().next() {
					Some('a' | 'e' | 'i' | 'o' | 'u') => "an",
					_ => "a",
				};

				Report::build(ReportKind::Error, (source_id, call_range.clone()))
					.with_code("E0110")
					.with_message(format!(
						"Expected a callable function or builtin, found {} {}",
						article,
						found.fg(Color::Red)
					))
					.with_label(
						Label::new((source_id, callee_range))
							.with_message(format!("this has type `{found}` and cannot be called"))
							.with_color(Color::Red),
					)
					.with_label(
						Label::new((source_id, call_range))
							.with_message("cannot call non-function value")
							.with_color(Color::Yellow),
					)
					.with_help("Only top-level functions, closures, and builtins can be invoked with `(...)`.")
					.finish()
					.eprint((source_id, Source::from(source_code)))
					.unwrap();
			},

			Self::DuplicateArgument {
				parameter_name,
				first_span,
				duplicate_span,
			} => {
				let dup_range: std::ops::Range<usize> = (*duplicate_span).into();
				let first_range: std::ops::Range<usize> = (*first_span).into();

				Report::build(ReportKind::Error, (source_id, dup_range.clone()))
					.with_code("E0113")
					.with_message(format!("Duplicate argument {} provided", parameter_name.fg(Color::Yellow)))
					.with_label(
						Label::new((source_id, first_range))
							.with_message("first supplied here")
							.with_color(Color::Cyan),
					)
					.with_label(
						Label::new((source_id, dup_range))
							.with_message(format!("duplicate argument `{parameter_name}`"))
							.with_color(Color::Red),
					)
					.with_help("Remove the redundant argument or provide it only once.")
					.finish()
					.eprint((source_id, Source::from(source_code)))
					.unwrap();
			},

			Self::CannotIndex {
				base_type,
				base_span,
				index_span,
			} => {
				let base_range: std::ops::Range<usize> = (*base_span).into();
				let index_range: std::ops::Range<usize> = (*index_span).into();

				Report::build(ReportKind::Error, (source_id, index_range.clone()))
					.with_code("E0109")
					.with_message(format!("Cannot index into value of type `{}`", base_type.fg(Color::Red)))
					.with_label(
						Label::new((source_id, base_range))
							.with_message(format!("this expression has type `{base_type}`"))
							.with_color(Color::Blue),
					)
					.with_label(
						Label::new((source_id, index_range))
							.with_message(format!("cannot index into `{base_type}`"))
							.with_color(Color::Red),
					)
					.with_help("Subscript indexing `[i]` is only supported on lists.")
					.finish()
					.eprint((source_id, Source::from(source_code)))
					.unwrap();
			},

			&Self::IndexOutOfBounds { index, len, span } => {
				Report::build(ReportKind::Error, (source_id, span.into_range()))
					.with_code("E0002")
					.with_message(format!("Index out of bounds: index {} for list of length {}", index, len))
					.with_label(
						Label::new((source_id, span.into_range()))
							.with_message(format!("Valid index range is 0..{}", len))
							.with_color(Color::Red),
					)
					.finish()
					.eprint((source_id, Source::from(source_code)))
					.unwrap();
			},

			&EvalError::TypeMismatch { expected, found, span } => {
				Report::build(ReportKind::Error, (source_id, span.into_range()))
					.with_code("E0003")
					.with_message(format!("Type mismatch: expected {}, found {}", expected, found))
					.with_label(
						Label::new((source_id, span.into_range()))
							.with_message(format!("Evaluated to {} here", found))
							.with_color(Color::Red),
					)
					.finish()
					.eprint((source_id, Source::from(source_code)))
					.unwrap();
			},

			&EvalError::MissingRequiredArgument {
				function_name: func_name,
				parameter_name: param_name,
				span,
			} => {
				Report::build(ReportKind::Error, (source_id, span.into_range()))
					.with_code("E0010")
					.with_message(format!("Missing required argument `{}` for function `{}`", param_name, func_name))
					.with_label(
						Label::new((source_id, span.into_range()))
							.with_message(format!("Missing argument `{}`", param_name))
							.with_color(Color::Red),
					)
					.finish()
					.eprint((source_id, Source::from(source_code)))
					.unwrap();
			},

			EvalError::UnexpectedNamedArgument {
				function_name,
				argument_name,
				span,
				similar,
				available,
			} => {
				let mut report = Report::build(ReportKind::Error, (source_id, span.into_range()))
					.with_code("E0011")
					.with_message(format!("Function `{}` has no parameter named `{}`", function_name, argument_name))
					.with_label(
						Label::new((source_id, span.into_range()))
							.with_message("Unknown parameter")
							.with_color(Color::Red),
					);

				if let Some(suggestion) = similar {
					report.set_help(format!("Did you mean `{}`?", suggestion));
				}
				if !available.is_empty() {
					report = report.with_note(format!("Available parameters: {}", available.join(", ").fg(Color::Cyan)));
				}

				report.finish().eprint((source_id, Source::from(source_code))).unwrap();
			},

			Self::WrongNumberOfArguments {
				function_name,
				expected_min,
				expected_max,
				given,
				span,
			} => {
				let expected = match expected_max {
					Some(max) if max == expected_min => format!("{expected_min}"),
					Some(max) => format!("{expected_min}..{max}"),
					None => format!("at least {expected_min}"),
				};

				let plural = |n: usize| if n == 1 { "argument" } else { "arguments" };

				Report::build(ReportKind::Error, (source_id, span.into_range()))
					.with_code("E0114")
					.with_message(format!(
						"Wrong number of arguments for function {}: expected {}, found {}",
						function_name.fg(Color::Cyan),
						expected.as_str().fg(Color::Green),
						given.fg(Color::Red),
					))
					.with_label(
						Label::new((source_id, span.into_range()))
							.with_message(format!(
								"takes {} {}, but {} {} supplied",
								expected,
								plural(*expected_min),
								given,
								plural(*given),
							))
							.with_color(Color::Red),
					)
					.finish()
					.eprint((source_id, Source::from(source_code)))
					.unwrap();
			},

			EvalError::ReturnTypeMismatch {
				function_name,
				expected,
				found,
				type_span,
				value_span,
			} => {
				let type_range: std::ops::Range<usize> = (*type_span).into();
				let value_range: std::ops::Range<usize> = (*value_span).into();

				Report::build(ReportKind::Error, (source_id, value_range.clone()))
					.with_code("E0115")
					.with_message(format!("Function {} returned an unexpected type", function_name.fg(Color::Cyan)))
					.with_label(
						Label::new((source_id, type_range))
							.with_message(format!("expected `{}` due to this return type", expected.fg(Color::Blue)))
							.with_color(Color::Blue),
					)
					.with_label(
						Label::new((source_id, value_range))
							.with_message(format!("evaluated to `{}` here", found.fg(Color::Red)))
							.with_color(Color::Red),
					)
					.with_help(format!(
						"Ensure the body evaluates to {} or update the `-> {}` annotation.",
						expected.fg(Color::Green),
						expected.fg(Color::Green)
					))
					.finish()
					.eprint((source_id, Source::from(source_code)))
					.unwrap();
			},

			Self::InvalidUnaryOperand {
				op,
				found,
				expected,
				operand_span,
				span,
			} => {
				Report::build(ReportKind::Error, (source_id, span.into_range()))
					.with_code("E0104")
					.with_message(format!(
						"Cannot apply unary operator {} to type {}",
						op.as_str().fg(Color::Yellow),
						found.fg(Color::Red)
					))
					.with_label(
						Label::new((source_id, (*operand_span).into()))
							.with_message(format!(
								"this expression has type {}, but {} expects {}",
								found.fg(Color::Red),
								op.as_str().fg(Color::Yellow),
								expected.fg(Color::Green)
							))
							.with_color(Color::Red),
					)
					.with_label(
						Label::new((source_id, span.into_range()))
							.with_message(format!("operator `{}` cannot be applied here", op.as_str()))
							.with_color(Color::Yellow),
					)
					.finish()
					.eprint((source_id, Source::from(source_code)))
					.unwrap();
			},

			Self::InvalidBinaryOperand {
				op,
				lhs_type,
				rhs_type,
				lhs_span,
				rhs_span,
			} => {
				let lhs_range: std::ops::Range<usize> = (*lhs_span).into();
				let rhs_range: std::ops::Range<usize> = (*rhs_span).into();

				Report::build(ReportKind::Error, (source_id, lhs_range.clone()))
					.with_code("E0108")
					.with_message(format!(
						"Cannot apply binary operator `{}` to types `{}` and `{}`",
						op.as_str().fg(Color::Yellow),
						lhs_type.fg(Color::Red),
						rhs_type.fg(Color::Red)
					))
					.with_label(
						Label::new((source_id, lhs_range))
							.with_message(format!("this operand has type `{lhs_type}`"))
							.with_color(Color::Red),
					)
					.with_label(
						Label::new((source_id, rhs_range))
							.with_message(format!("this operand has type `{rhs_type}`"))
							.with_color(Color::Red),
					)
					.with_help(format!("Binary operator `{}` requires compatible operand types.", op.as_str()))
					.finish()
					.eprint((source_id, Source::from(source_code)))
					.unwrap();
			},

			Self::CannotAccessField {
				base_type,
				field_name,
				base_span,
				field_span,
			} => {
				let base_range: std::ops::Range<usize> = (*base_span).into();
				let field_range: std::ops::Range<usize> = (*field_span).into();

				Report::build(ReportKind::Error, (source_id, field_range.clone()))
					.with_code("E0107")
					.with_message(format!(
						"Cannot access field `{}` on type `{}`",
						field_name.fg(Color::Yellow),
						base_type.fg(Color::Red)
					))
					.with_label(
						Label::new((source_id, base_range))
							.with_message(format!("this expression has type `{base_type}`"))
							.with_color(Color::Blue),
					)
					.with_label(
						Label::new((source_id, field_range))
							.with_message(format!("field access `. {field_name}` is not valid on `{base_type}`"))
							.with_color(Color::Red),
					)
					.with_help("Field access `.` is only supported on records.")
					.finish()
					.eprint((source_id, Source::from(source_code)))
					.unwrap();
			},

			Self::MissingField {
				field_name,
				available,
				similar,
				base_span,
				field_span,
			} => {
				let base_range: std::ops::Range<usize> = (*base_span).into();
				let field_range: std::ops::Range<usize> = (*field_span).into();

				let mut report = Report::build(ReportKind::Error, (source_id, field_range.clone()))
					.with_code("E0106")
					.with_message(format!("No field `{}` on record", field_name.fg(Color::Red)))
					.with_label(
						Label::new((source_id, base_range))
							.with_message("record defined or evaluated here")
							.with_color(Color::Blue),
					)
					.with_label(
						Label::new((source_id, field_range))
							.with_message(format!("field `{}` does not exist", field_name))
							.with_color(Color::Red),
					);

				if let Some(suggestion) = similar {
					report = report.with_help(format!("A field with a similar name exists: `{}`", suggestion.fg(Color::Yellow)));
				} else if !available.is_empty() {
					report = report.with_note(format!("Available fields on this record: {}", available.join(", ").fg(Color::Cyan)));
				}

				report.finish().eprint((source_id, Source::from(source_code))).unwrap();
			},
		}
	}
}
