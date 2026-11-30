use std::collections::HashMap;
use super::{
	span::{Span, Spanned},
	ast::Type,
	error::{EvalError, find_similar},
};

pub const BUILTIN_TYPES: &[&str] = &["bool", "int", "float", "spline", "surface"];

#[derive(Clone, Debug, Default)]
pub struct TypeRegistry<'t> {
	/// Maps alias names to canonical types: "Vec3" -> Type::Record(...)
	pub aliases: HashMap<&'t str, (Type<'t>, Span)>,
}

impl<'t> TypeRegistry<'t> {
	pub fn new() -> Self { Self::default() }

	/// Registers a new type alias, sorting record fields and checking for collisions.
	pub fn define(&mut self, name: &'t str, mut ty: Type<'t>, name_span: Span) -> Result<(), EvalError<'t>> {
		if let Some((_, prev_span)) = self.aliases.get(name) {
			return Err(EvalError::DuplicateTypeAlias {
				name,
				first_span: *prev_span,
				duplicate_span: name_span,
			});
		}

		// Canonicalize record field order
		if let Type::Record(ref mut fields) = ty {
			fields.sort_unstable_by_key(|&(k, _)| k);
		}

		self.aliases.insert(name, (ty, name_span));
		Ok(())
	}

	/// Public entry point for fully resolving a type down to its canonical structural form.
	pub fn resolve(&self, ty: &Type<'t>, span: Span) -> Result<Type<'t>, EvalError<'t>> {
		let mut stack = Vec::new();
		self.resolve_internal(ty, span, &mut stack)
	}

	/// Recursively unfolds `Type::Named` identifiers into structural types.
	///
	/// - Tracks `stack: &mut Vec<(&'t str, Span)>` to catch recursive/cyclic expansion.
	/// - Deeply unwraps nested `Type::List` and `Type::Record` members.
	/// - Emits `EvalError::CyclicTypeAlias` if an alias transitively references itself.
	/// - Emits `EvalError::UnknownType` with Levenshtein candidates if an identifier is missing.
	pub fn resolve_internal(&self, ty: &Type<'t>, span: Span, stack: &mut Vec<(&'t str, Span)>) -> Result<Type<'t>, EvalError<'t>> {
		match ty {
			Type::Named(name) => {
				// 1. Check for infinite recursion/cycle in active resolution stack
				if let Some(cycle_start_idx) = stack.iter().position(|&(n, _)| n == *name) {
					let mut cycle_path: Vec<(&'t str, Span)> = stack[cycle_start_idx..].to_vec();
					// Append closing node to visualize: A -> B -> A
					cycle_path.push((*name, span));

					return Err(EvalError::CyclicTypeAlias {
						name: *name,
						cycle_path,
						span,
					});
				}

				// 2. Fetch registered definition
				if let Some((target_ty, decl_span)) = self.aliases.get(name) {
					stack.push((*name, *decl_span));
					let resolved = self.resolve_internal(target_ty, *decl_span, stack);
					stack.pop();
					resolved
				} else {
					// 3. Unresolved type reference: compile typo suggestions
					let available = self.all_known_type_names();
					let similar = find_similar(name, &available);

					Err(EvalError::UnknownType {
						name,
						available,
						similar,
						span,
					})
				}
			},

			Type::List(inner) => {
				let resolved_inner = self.resolve_internal(&inner.node, inner.span, stack)?;
				Ok(Type::List(Box::new(Spanned{node: resolved_inner, span: inner.span})))
			},

			Type::Record(fields) => {
				let mut resolved_fields = Vec::with_capacity(fields.len());
				for (fname, fty) in fields {
					let resolved_fty = self.resolve_internal(&fty.node, fty.span, stack)?;
					resolved_fields.push((*fname, Spanned{node: resolved_fty, span: fty.span}));
				}
				// Ensure alphabetical field ordering is preserved
				resolved_fields.sort_unstable_by_key(|&(k, _)| k);
				Ok(Type::Record(resolved_fields))
			},

			// Primitive scalar types (Int, Float, Bool, String, Geometry, Unit) are already canonical
			concrete => Ok(concrete.clone()),
		}
	}

	/// Aggregates all registered aliases alongside native CAD primitives.
	pub fn all_known_type_names(&self) -> Vec<&'t str> {
		let mut names: Vec<&'t str> = BUILTIN_TYPES.to_vec();
		names.extend(self.aliases.keys());
		names.sort_unstable();
		names
	}

	/*pub fn resolve_named(&self, name: &'t str, span: Span, stack: &mut Vec<(&'t str, Span)>) -> Result<Type<'t>, EvalError<'t>> {
		// 1. Cycle detection
		if let Some(cycle_start) = stack.iter().position(|&(n, _)| n == name) {
			let mut cycle_path = stack[cycle_start..].to_vec();
			cycle_path.push((name, span));
			return Err(EvalError::CyclicTypeAlias { name, cycle_path, span });
		}

		// 2. Lookup alias definition
		if let Some((target_ty, decl_span)) = self.aliases.get(name) {
			stack.push((name, *decl_span));
			let resolved = self.resolve_internal(target_ty, *decl_span, stack)?;
			stack.pop();
			Ok(resolved)
		} else {
			// 3. Unknown identifier diagnostic with Levenshtein typo suggestion
			let available = self.all_known_type_names();
			let similar = super::error::find_similar(name, &available);
			Err(EvalError::UnknownType {
				name,
				available,
				similar,
				span,
			})
		}
	}*/
}
