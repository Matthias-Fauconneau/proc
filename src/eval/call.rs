use super::{Result, span::Span, Parameter, CallArg, Value, Environment, EvalError, HashMap};

#[derive(Debug, Clone)]
pub struct EvaluatedArg<'t> {
	pub name: Option<&'t str>,
	pub value: Value<'t>,
	pub span: Span,
}
impl<'t> EvaluatedArg<'t> {
	pub fn as_int(&self) -> Result<'t, i64> { self.value.as_int(self.span) }
	pub fn as_uint(&self) -> Result<'t, u64> { self.value.as_uint(self.span) }
	pub fn as_float(&self) -> Result<'t, f32> { self.value.as_float(self.span) }
}

impl<'t> Environment<'t> {
	/// Evaluates a slice of AST `CallArg<'t>` nodes in the current lexical environment.
	///
	/// Preserves parameter identifiers (borrowed from source `&'t str`), source byte spans
	/// (copyable `SimpleSpan`), and reports the exact span if an argument expression fails.
	pub fn eval_args(&mut self, args: &[CallArg<'t>]) -> Result<'t, Vec<EvaluatedArg<'t>>> {
		Ok(args
			.iter()
			.map(|arg| {
				Ok(EvaluatedArg {
					name: arg.name,
					value: self.eval_expr(&arg.value)?,
					span: arg.value.span,
				})
			})
			.try_collect()?)
	}
}

/// Binds evaluated arguments to declared parameters in a new child execution scope.
///
/// Order of precedence and checks:
/// 1. Reject duplicate keyword arguments provided directly at the call site.
/// 2. Validate total argument count against required and optional bounds.
/// 3. Map positional arguments to positional parameter slots.
/// 4. Map named arguments to matching parameters; flag duplicates if already assigned positionally.
/// 5. Evaluate parameter default expressions within the call scope for unassigned parameters.
/// 6. Ensure all required parameters are resolved.
/// 7. Reject extraneous named arguments with Levenshtein suggestions.
pub fn bind_parameters<'t>(
	function_name: &'t str,
	parameters: &[Parameter<'t>],
	arguments: &[EvaluatedArg<'t>],
	call_span: Span,
	parent_env: &Environment<'t>,
) -> Result<'t, Environment<'t>> {
	let min_params = parameters.iter().filter(|p| p.default.is_none()).count();
	let max_params = parameters.len();

	// 1. Enforce overall arity bounds
	if arguments.len() < min_params || arguments.len() > max_params {
		return Err(EvalError::WrongNumberOfArguments {
			function_name,
			expected_min: min_params,
			expected_max: Some(max_params),
			given: arguments.len(),
			span: call_span,
		});
	}

	// 2. Reject duplicate named arguments in the call site: foo(x: 1, x: 2)
	let mut seen_named: HashMap<&'t str, Span> = HashMap::with_capacity(arguments.len());
	for arg in arguments {
		if let Some(arg_name) = arg.name {
			if let Some(first_span) = seen_named.insert(arg_name, arg.span) {
				return Err(EvalError::DuplicateArgument {
					parameter_name: arg_name,
					first_span,
					duplicate_span: arg.span,
				});
			}
		}
	}

	// 3. Prepare child scope and track bound parameter sites
	let mut call_scope = parent_env.enter_scope();
	let mut bound_params: HashMap<&'t str, (Value<'t>, Span)> = HashMap::with_capacity(parameters.len());

	let unnamed_args: Vec<&EvaluatedArg<'t>> = arguments.iter().filter(|a| a.name.is_none()).collect();

	// 4. Bind positional arguments
	for (i, arg) in unnamed_args.into_iter().enumerate() {
		if let Some(param) = parameters.get(i) {
			bound_params.insert(param.name, (arg.value.clone(), arg.span));
		}
	}

	// 5. Bind named arguments and detect collisions with positional ones: foo(1, x: 2)
	for arg in arguments {
		if let Some(arg_name) = arg.name {
			if let Some(param) = parameters.iter().find(|p| p.name == arg_name) {
				if let Some((_, first_span)) = bound_params.get(param.name) {
					return Err(EvalError::DuplicateArgument {
						parameter_name: arg_name,
						first_span: *first_span,
						duplicate_span: arg.span,
					});
				}
				bound_params.insert(param.name, (arg.value.clone(), arg.span));
			}
		}
	}

	// 6. Resolve defaults for unbound parameters and inject into scope
	for parameter in parameters {
		let parameter_name = parameter.name;

		let val = match bound_params.remove(parameter_name) {
			Some((v, _)) => v,
			None => {
				if let Some(default_expr) = &parameter.default {
					call_scope.eval_expr(default_expr)?
				} else {
					return Err(EvalError::MissingRequiredArgument {
						function_name,
						parameter_name,
						span: call_span,
					});
				}
			},
		};

		call_scope.define(parameter_name, val);
	}

	// 7. Verify no unrecognized named arguments were passed
	for argument in arguments {
		if let Some(argument_name) = argument.name {
			if !parameters.iter().any(|p| p.name == argument_name) {
				let available = parameters.iter().map(|p| p.name).collect::<Vec<_>>();
				let similar = super::error::find_similar(argument_name, &available);

				return Err(EvalError::UnexpectedNamedArgument {
					function_name,
					argument_name,
					available,
					span: argument.span,
					similar,
				});
			}
		}
	}

	Ok(call_scope)
}

/// Invokes a callable runtime value (`Function` or `Builtin`).
pub fn invoke_callable<'t>(
	callee: &Value<'t>,
	args: &[EvaluatedArg<'t>],
	call_span: Span,
) -> Result<'t> {
	match callee {
		Value::Function {
			name,
			parameters,
			return_type,
			body,
			captured_env,
		} => {
			let func_label = name.unwrap_or("<closure>");
			let mut call_scope = bind_parameters(func_label, parameters, args, call_span, captured_env)?;

			// 1. Evaluate body
			let return_value = call_scope.eval_expr(body)?;

			// 2. Validate return type contract if specified
			if let Some(expected_type) = return_type {
				if !return_value.matches_type(&expected_type.node, &captured_env.type_registry.borrow(), call_span)? {
					return Err(EvalError::ReturnTypeMismatch {
						function_name: func_label,
						expected: expected_type.node.to_string(),
						found: return_value.type_name(),
						type_span: expected_type.span,
						value_span: body.span,
					});
				}
			}

			Ok(return_value)
		},

		Value::Builtin { implementation, .. } => implementation(args, call_span),

		other => Err(EvalError::NotCallable {
			found: other.type_name(),
			callee_span: call_span,
			call_span,
		}),
	}
}
