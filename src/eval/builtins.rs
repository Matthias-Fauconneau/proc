use std::rc::Rc;
pub(crate) use crate::eval::{*, call::EvaluatedArg, Result};

// --- Helpers ---
pub(crate) fn register_builtin<'t>(env: &mut Environment<'t>, name: &'t str, func: impl Fn(&[EvaluatedArg<'t>], Span) -> Result<'t> +'t) {
	env.define(name, Value::Builtin {
		name,
		implementation: Rc::new(func),
	});
}

fn args<'a, 't, const N: usize>(
	function_name: &'t str,
	args: &'a [EvaluatedArg<'t>],
	span: Span,
) -> Result<'t, [&'a EvaluatedArg<'t>; N]> {
	Ok(
		<&[_; N]>::try_from(args)
			.map_err(|_| EvalError::WrongNumberOfArguments {
				function_name,
				expected_min: N,
				expected_max: None,
				given: args.len(),
				span,
			})?
			.each_ref(), //does not .map(|arg| arg.value) so that we can use FromArg which autopass the span
	)
}

pub(crate) fn run_builtin<'t, const N: usize>(
	function_name: &'t str,
	args: &[EvaluatedArg<'t>],
	span: Span,
	f: impl Fn([&EvaluatedArg<'t>; N]) -> Result<'t>,
) -> Result<'t> {
	Ok(f(self::args::<N>(function_name, args, span)?)?)
}

pub(crate) fn wrap<'t, const N: usize>(
	name: &'t str,
	f: impl Fn([&EvaluatedArg<'t>; N]) -> Result<'t> +'t,
) -> impl Fn(&[EvaluatedArg<'t>], Span) -> Result<'t> {
	move |args, call_span| -> Result<'t> { run_builtin::<N>(name, args, call_span, &f) }
}

pub(crate) fn register<'t, const N: usize>(
	env: &mut Environment<'t>,
	name: &'t str,
	f: impl Fn([&EvaluatedArg<'t>; N]) -> Result<'t> +'t,
) {
	register_builtin(env, name, wrap::<N>(name, f));
}

pub struct Args<'a, 't> {
	function_name: &'t str,
	parameters: &'t [&'t str],
	slots: Vec<Option<(&'a Value<'t>, Span)>>,
	pub(crate) call_span: Span,
	defused: bool,
}

impl<'a, 't> Args<'a, 't> {
	/// Constructs and pre-maps arguments to fixed parameter slots.
	/// Immediately flags duplicate assignments, positional overflows, and unknown keywords.
	pub fn new(
		function_name: &'t str,
		parameters: &'t [&'t str],
		arguments: &'a [EvaluatedArg<'t>],
		call_span: Span,
	) -> Result<'t, Self> {
		let mut slots: Vec<Option<(&'a Value<'t>, Span)>> = vec![None; parameters.len()];
		let mut positional_idx = 0;

		for argument in arguments {
			if let Some(argument_name) = argument.name {
				// Named argument: resolve slot index by key
				if let Some(idx) = parameters.iter().position(|&p| p == argument_name) {
					if let Some((_, prev_span)) = slots[idx] {
						return Err(EvalError::DuplicateArgument {
							parameter_name: argument_name,
							first_span: prev_span,
							duplicate_span: argument.span,
						});
					}
					slots[idx] = Some((&argument.value, argument.span));
				} else {
					let similar = super::error::find_similar(argument_name, parameters);
					return Err(EvalError::UnexpectedNamedArgument {
						function_name,
						argument_name,
						available: parameters.to_vec(),
						span: argument.span,
						similar,
					});
				}
			} else {
				// Positional argument: map directly to next slot index
				if positional_idx >= parameters.len() {
					return Err(EvalError::WrongNumberOfArguments {
						function_name,
						expected_min: 0,
						expected_max: Some(parameters.len()),
						given: arguments.len(),
						span: argument.span,
					});
				}

				if let Some((_, prev_span)) = slots[positional_idx] {
					return Err(EvalError::DuplicateArgument {
						parameter_name: parameters[positional_idx],
						first_span: prev_span,
						duplicate_span: argument.span,
					});
				}

				slots[positional_idx] = Some((&argument.value, argument.span));
				positional_idx += 1;
			}
		}
		Ok(Self {
			function_name,
			parameters,
			slots,
			call_span,
			defused: false,
		})
	}

	/// Explicitly defuse the drop guard when an early error occurs (e.g. from `?`).
	#[inline]
	pub fn defuse(&mut self) { self.defused = true; }

	/// Extracts an argument from a fixed slot index.
	pub fn nth<T: FromValue<'t>>(&mut self, idx: usize) -> Result<'t, Option<T>> {
		match self.slots[idx].take() {
			Some((val, span)) => Ok(Some(T::from_value(val, span).inspect_err(|_| self.defuse())?)),
			None => Ok(None),
		}
	}

	/// Extracts an argument by parameter name using its fixed index.
	pub fn named<T: FromValue<'t>>(&mut self, key: &'static str) -> Result<'t, Option<T>> {
		let idx = self
			.parameters
			.iter()
			.position(|&p| p == key)
			.expect("internal error: unknown parameter query");
		self.nth(idx)
	}

	/// Extracts a required argument from its fixed slot. Errors if unoccupied.
	pub fn get<T: FromValue<'t>>(&mut self, key: &'static str) -> Result<'t, T> {
		match self.named::<T>(key)? {
			Some(v) => Ok(v),
			None => {
				self.defuse();
				Err(EvalError::MissingRequiredArgument {
					function_name: self.function_name,
					parameter_name: key,
					span: self.call_span,
				})
			},
		}
	}

	/// Extracts an argument from its fixed slot, falling back to a default if unoccupied.
	pub fn get_or<T: FromValue<'t>>(&mut self, key: &'static str, default: T) -> Result<'t, T> {
		Ok(self.named::<T>(key)?.unwrap_or(default))
	}

	/// Defuses the extractor: verifies that all slots were extracted by the builtin implementation.
	/// Ensures builtins don't leave slots unread.
	pub fn verify_all_consumed(mut self) -> Result<'t, ()> {
		self.defuse();
		for (idx, slot) in self.slots.iter().enumerate() {
			if let Some((_, span)) = slot {
				return Err(EvalError::UnexpectedNamedArgument {
					function_name: self.function_name,
					argument_name: self.parameters[idx],
					available: self.parameters.to_vec(),
					span: *span,
					similar: None,
				});
			}
		}
		Ok(())
	}
}
impl<'a, 't> Drop for Args<'a, 't> {
	fn drop(&mut self) {
		// Do not panic if already unwinding/panicking, or if defused via error/verification
		if !self.defused && !std::thread::panicking() {
			panic!(
				"Compiler bug: `Args` for builtin `{}` was dropped without checking argument consumption. \
                Ensure `verify_all_consumed()` is invoked or wrap the call in `run_builtin`.",
				self.function_name
			);
		}
	}
}

pub(crate) fn run_builtin_with_named_args<'a, 'e, 't: 'e>(
	function_name: &'t str,
	parameters: &'t [&'t str],
	args: &'a [EvaluatedArg<'t>],
	call_span: Span,
	body: impl 'e + Fn(&mut Args<'a, 't>) -> Result<'t>,
) -> Result<'t> {
	let mut extractor = Args::new(function_name, parameters, args, call_span)?;

	// Execute the user builtin
	let result = body(&mut extractor).inspect_err(|_| extractor.defuse())?;

	// Automatically check that every arg was fetched exactly once
	extractor.verify_all_consumed()?;

	Ok(result)
}

pub(crate) fn wrap_with_named_args<'t>(
	name: &'t str,
	parameters: &'t [&'t str],
	f: impl Fn(&mut Args<'_, 't>) -> Result<'t>,
) -> impl Fn(&[EvaluatedArg<'t>], Span) -> Result<'t> {
	move |args, call_span| -> Result<'t> { run_builtin_with_named_args(name, parameters, args, call_span, &f) }
}

pub(crate) fn register_with_named_args<'t>(
	env: &mut Environment<'t>,
	name: &'t str,
	parameters: &'t [&'t str],
	f: impl Fn(&mut Args<'_, 't>) -> Result<'t> +'t,
) {
	register_builtin(env, name, wrap_with_named_args(name, parameters, f));
}

pub fn register_core_builtins<'t>(ref mut env: &mut Environment<'t>) {
	// --- Functions ---
	// --- Maths ---
	macro_rules! builtin {
		($($id:ident $path:path),*) => {{$(register(env, stringify!($id), move |[x]:[&EvaluatedArg<'t>;1]| Ok(Value::Float(x.as_float()?.$id()))); )*}};
    }
	builtin! {sin f32::sin, cos f32::cos, sqrt f32::sqrt, abs f32::abs, exp f32::exp}
	register(env, "int", &|[x]: [&EvaluatedArg<'t>; _]| {
		Ok(Value::Integer(x.as_float()? as i64))
	});
	// --- Collections ---
	register(env, "range", &|[start, end]: [&EvaluatedArg<'t>; _]| {
		Ok(Value::List((start.as_int()?..end.as_int()?).map(Value::Integer).collect()))
	});
}
