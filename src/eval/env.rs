use std::{cell::RefCell, rc::Rc, collections::HashMap};
use super::{
	ast::{
		Item, Program,
		span::{Span, Spanned},
	},
	error::Result,
	Value,
	types::TypeRegistry,
	EvaluatedArg, TypeError,
};

/// An individual lexical scope level storing local bindings.
#[derive(Debug, Default)]
pub struct Scope<'t> {
	pub bindings: HashMap<&'t str, Spanned<Value<'t>>>,
	pub parent: Option<Rc<RefCell<Scope<'t>>>>,
}

impl<'t> Scope<'t> {
	pub fn new() -> Self {
		Self {
			bindings: HashMap::new(),
			parent: None,
		}
	}

	pub fn with_parent(parent: Rc<RefCell<Scope<'t>>>) -> Self {
		Self {
			bindings: HashMap::new(),
			parent: Some(parent),
		}
	}
}

/// The runtime environment holding the active lexical scope pointer.
#[derive(Clone, Debug)]
pub struct Environment<'t> {
	pub current: Rc<RefCell<Scope<'t>>>,
	/// Global type registry containing hoisted aliases and cyclic checking.
	pub type_registry: Rc<RefCell<TypeRegistry<'t>>>,
}

impl<'t> Environment<'t> {
	/// Creates a fresh root environment (global scope).
	pub fn new_root() -> Self {
		Self {
			current: Rc::new(RefCell::new(Scope::new())),
			type_registry: Rc::new(RefCell::new(TypeRegistry::new())),
		}
	}

	/// Spawns a child lexical environment referencing `self` as the parent.
	///
	/// Ideal for function bodies, closures, and block scopes. Dropping the
	/// returned `Environment` cleanly exits the scope.
	pub fn enter_scope(&self) -> Self {
		Self {
			current: Rc::new(RefCell::new(Scope::with_parent(Rc::clone(&self.current)))),
			type_registry: Rc::clone(&self.type_registry),
		}
	}

	/// Defines or shadows a variable binding in the current innermost scope.
	//pub fn define(&self, name: &'t str, value: Value<'t>) { self.current.borrow_mut().bindings.insert(name, value); }

	/// Looks up a variable by walking upward through parent scopes.
	pub fn get(&self, name: &str) -> Option<Spanned<Value<'t>>> {
		let mut curr = Some(Rc::clone(&self.current));

		while let Some(scope_rc) = curr {
			let scope = scope_rc.borrow();
			if let Some(value) = scope.bindings.get(name) {
				return Some(value.clone());
			}
			curr = scope.parent.as_ref().map(Rc::clone);
		}

		None
	}

	/// Collects all currently accessible identifiers across all visible scopes.
	pub fn visible_names(&self) -> Vec<&'t str> {
		let mut names = Vec::new();
		let mut curr = Some(Rc::clone(&self.current));

		while let Some(scope_rc) = curr {
			let scope = scope_rc.borrow();
			for key in scope.bindings.keys() {
				let name = *key;
				if !names.contains(&name) {
					names.push(name);
				}
			}
			curr = scope.parent.as_ref().map(Rc::clone);
		}

		names
	}

	/// Looks up a variable, returning a rich `UnboundVariable` error with
	/// Levenshtein typo suggestion if the symbol does not exist.
	pub fn lookup(&self, name: &'t str, span: Span) -> Result<'t, Spanned<Value<'t>>> {
		if let Some(value) = self.get(name) {
			return Ok(value);
		}

		let available = self.visible_names();
		let similar = super::error::find_similar(name, &available);

		Err(TypeError::UndefinedVariable {
			name,
			available,
			similar,
			span,
		})
	}

	/// Loads top-level declarations (functions, constants) into the root scope.
	pub fn load_program(&mut self, program: &'t Program<'t>) -> Result<'t, ()> {
		// --- Pass 1: Hoist type aliases and register signatures ---
		for item in &program.items {
			if let Spanned {
				inner: Item::TypeAlias { name, target },
				..
			} = item
			{
				self.type_registry
					.borrow_mut()
					.define(name.inner, target.inner.clone(), name.span)?;
			}
		}

		// Validate that all aliases resolve without cycles
		for (_name, ty) in &self.type_registry.borrow().aliases {
			self.type_registry.borrow().resolve_type(ty)?;
		}

		// --- Pass 2: Bind top-level lets and functions ---
		for Spanned { inner: item, .. } in &program.items {
			match item {
				Item::TypeAlias { .. } => {}, // Already hoisted
				Item::Binding { name, expr, .. } => {
					let evaluated = self.eval_expr(expr)?;
					self.bind(name.inner, Spanned::new(evaluated,expr.span));
				},
				Item::FunctionDef {
					name,
					parameters,
					return_type,
					body,
				} => {
					let func_val = Value::Function {
						name: Some(name.inner),
						parameters: parameters.clone(),
						return_type: return_type.clone(),
						body: Rc::new(body.clone()),
						captured_env: self.clone(), // Snapshot lexical environment
					};
					self.bind(name.inner, Spanned::new(func_val, body.span));
				},
			}
		}
		Ok(())
	}

	/// Invokes a zero-argument top-level entry point function by name (e.g., "main").
	pub fn invoke_entry(&mut self, entry_name: &'t str, span: Span, args: &[EvaluatedArg<'t>]) -> Result<'t> {
		let callee = self.lookup(entry_name, span)?.clone();
		self.invoke_callable(callee, args, span)
	}
}
