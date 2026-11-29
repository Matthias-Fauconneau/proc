use std::collections::HashMap;
use std::rc::Rc;
use crate::ast::*;
use crate::{Spline, Surface, Frame};

#[derive(Debug, Clone, PartialEq)]
pub enum Value<'t> {
    List(Vec<Value<'t>>),
    Tuple(HashMap<&'t str, Value<'t>>),
    Closure {
        parameters: Vec<Parameter<'t>>,
        body: Block<'t>,
        captured_env: Environment<'t>,
    },

    Function(&'t str),
    Builtin(&'t str),

    Bool(bool),
    Integer(i64),
    Float(f32),

    Spline(Rc<Spline>),
    Surface(Rc<Surface>),
    //Volume(Rc<Volume>),
}

impl Value<'_> {
    pub fn as_float(&self) -> Result<f32, String> {
        match self {
            Value::Float(f) => Ok(*f),
            Value::Integer(i) => Ok(*i as f32),
            other => Err(format!("Expected Float/Number, found {other:?}")),
        }
    }

    pub fn as_int(&self) -> Result<i64, String> {
        match self {
            Value::Integer(i) => Ok(*i),
            Value::Float(f) => Ok(*f as i64),
            other => Err(format!("Expected Integer, found {other:?}")),
        }
    }

    pub fn as_bool(&self) -> Result<bool, String> {
        match self {
            Value::Bool(b) => Ok(*b),
            other => Err(format!("Expected Bool, found {other:?}")),
        }
    }
}

pub trait FromValue<'t>: Sized {
    fn from_value(value: &Value<'t>) -> Result<Self, String>;
}

impl FromValue<'_> for f32 {
    fn from_value(value: &Value) -> Result<Self, String> {
        value.as_float()
    }
}

impl FromValue<'_> for u64 {
    fn from_value(value: &Value) -> Result<Self, String> {
        value.as_int().map(|i| i as u64)
    }
}

impl FromValue<'_> for i64 {
    fn from_value(value: &Value) -> Result<Self, String> {
        value.as_int()
    }
}

impl FromValue<'_> for usize {
    fn from_value(value: &Value) -> Result<Self, String> {
        let i = value.as_int()?;
        if i < 0 {
            return Err(format!("Expected non-negative integer, found {i}"));
        }
        Ok(i as usize)
    }
}

impl FromValue<'_> for bool {
    fn from_value(value: &Value) -> Result<Self, String> {
        value.as_bool()
    }
}

impl<'t> FromValue<'t> for Value<'t> {
    fn from_value(value: &Value<'t>) -> Result<Self, String> {
        Ok(value.clone())
    }
}

impl<'t, T: FromValue<'t>> FromValue<'t> for Vec<T> {
    fn from_value(value: &Value<'t>) -> Result<Self, String> {
        match value {
            Value::List(list) => list.iter().map(T::from_value).collect(),
            other => Err(format!("Expected List, found {other:?}")),
        }
    }
}

impl FromValue<'_> for [f32; 3] {
    fn from_value(value: &Value) -> Result<Self, String> {
        match value {
            Value::Tuple(map) if ["x","y","z"].iter().all(|k| map.contains_key(k)) => {
                let x = map.get("x").ok_or("Missing field 'x'")?.as_float()?;
                let y = map.get("y").ok_or("Missing field 'y'")?.as_float()?;
                let z = map.get("z").ok_or("Missing field 'z'")?.as_float()?;
                Ok([x, y, z])
            },
            Value::Tuple(map) if ["r","g","b"].iter().all(|k| map.contains_key(k)) => {
                let x = map.get("r").ok_or("Missing field 'r'")?.as_float()?;
                let y = map.get("g").ok_or("Missing field 'g'")?.as_float()?;
                let z = map.get("b").ok_or("Missing field 'b'")?.as_float()?;
                Ok([x, y, z])
            }
            other => Err(format!("Expected {{x, y, z}}|{{r, g, b}} tuple, found {other:?}")),
        }
    }
}

impl FromValue<'_> for Frame {
    fn from_value(value: &Value) -> Result<Self, String> {
        let map = match value {
            Value::Tuple(m) => m,
            other => return Err(format!("Expected Frame record {{ position, tangent, normal, scale }}, found {other:?}")),
        };

        let position = map.get("position")
            .ok_or("Frame missing 'position'".to_string())
            .and_then(<[f32; 3]>::from_value)?;

        let tangent = map.get("tangent")
            .ok_or("Frame missing 'tangent'".to_string())
            .and_then(<[f32; 3]>::from_value)?;

        let normal = map.get("normal")
            .ok_or("Frame missing 'normal'".to_string())
            .and_then(<[f32; 3]>::from_value)?;

        let scale = match map.get("scale") {
            Some(Value::Float(f)) => [*f, *f, *f],
            Some(Value::Tuple(_)) => <[f32; 3]>::from_value(map.get("scale").unwrap())?,
            _ => [1., 1., 1.],
        };

        fn cross(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {[
	        a[1] * b[2] - a[2] * b[1],
	        a[2] * b[0] - a[0] * b[2],
	        a[0] * b[1] - a[1] * b[0],
		]}
        Ok(Frame{position, tangent, normal, binormal: cross(tangent, normal), scale})
    }
}

impl FromValue<'_> for std::rc::Rc<Spline> {
    fn from_value(value: &Value) -> Result<Self, String> {
        match value {
            Value::Spline(s) => Ok(s.clone()),
            other => Err(format!("Expected Spline, found {other:?}")),
        }
    }
}

impl FromValue<'_> for std::rc::Rc<Surface> {
    fn from_value(value: &Value) -> Result<Self, String> {
        match value {
            Value::Surface(s) => Ok(s.clone()),
            other => Err(format!("Expected Surface, found {other:?}")),
        }
    }
}

pub struct Args<'t> {
    raw: Vec<(Option<&'t str>, Value<'t>)>,
    consumed: Vec<bool>,
}

impl<'t> Args<'t> {
    pub fn new(args: Vec<(Option<&'t str>, Value<'t>)>) -> Self {
        Self { consumed: vec![false; args.len()], raw: args }
    }

    /// Fetches an argument by name or positional index.
    pub fn get<T: FromValue<'t>>(&mut self, name: &str, pos: usize) -> Result<T, String> {
        // 1. Try named match
        for (i, (label, val)) in self.raw.iter().enumerate() {
            if label.as_deref() == Some(name) {
                self.consumed[i] = true;
                return T::from_value(val);
            }
        }

        // 2. Fall back to positional index (only if unlabelled)
        if pos < self.raw.len() && !self.consumed[pos] && self.raw[pos].0.is_none() {
            self.consumed[pos] = true;
            return T::from_value(&self.raw[pos].1);
        }

        Err(format!("Missing required argument '{name}' (position {pos})"))
    }

    /// Fetches an optional argument with a fallback default.
    pub fn get_or<T: FromValue<'t>>(&mut self, name: &str, pos: usize, default: T) -> T {
        self.get::<T>(name, pos).unwrap_or(default)
    }

    /*/// Fetches an optional argument returning `Option<T>`.
    pub fn get_opt<T: FromValue<'t>>(&mut self, name: &str, pos: usize) -> Result<Option<T>, String> {
        match self.get::<T>(name, pos) {
            Ok(val) => Ok(Some(val)),
            Err(_) => Ok(None),
        }
    }*/

    /// Verifies that no unrecognized arguments were passed.
    pub fn check_exhausted(&self, fn_name: &str) -> Result<(), String> {
        for (i, &consumed) in self.consumed.iter().enumerate() {
            if !consumed {
                let arg_desc = match &self.raw[i].0 {
                    Some(name) => format!("named '{name}'"),
                    None => format!("positional #{i}"),
                };
                return Err(format!("Unexpected argument {arg_desc} passed to '{fn_name}'"));
            }
        }
        Ok(())
    }
}

#[derive(Debug, Default, Clone, PartialEq)]
pub struct Environment<'t> {
	frames: Vec<HashMap<&'t str, Value<'t>>>,
}

impl<'t> Environment<'t> {
    pub fn new() -> Self {
        Self {
            frames: vec![HashMap::new()],
        }
    }

    pub fn push_scope(&mut self) {
        self.frames.push(HashMap::new());
    }

    pub fn pop_scope(&mut self) {
        self.frames.pop();
    }

    pub fn define(&mut self, name: &'t str, val: Value<'t>) {
        if let Some(frame) = self.frames.last_mut() {
            frame.insert(name, val);
        }
    }

    pub fn get(&self, name: &'t str) -> Option<Value<'t>> {
        for frame in self.frames.iter().rev() {
            if let Some(val) = frame.get(name) {
                return Some(val.clone());
            }
        }
        None
    }
}

pub struct Interpreter<'t> {
    pub global_env: Environment<'t>,
    pub functions: HashMap<&'t str, Function<'t>>,
}

impl<'t> Interpreter<'t> {
    pub fn new(module: Module<'t>) -> Self {
        let mut functions = HashMap::new();
        for f in module.functions {
            functions.insert(f.name, f);
        }

        let mut interp = Self {
            global_env: Environment::new(),
            functions,
        };

        interp.register_builtins();
        interp
    }

    fn register_builtins(&mut self) {
        let builtins = [
            "abs", "sin", "cos", "sqrt", "int",
            "range",
            "place",
            "spline", "eval_frame",
            "rand",
            "grid_mesh",
            "combine",
        ];

        for name in builtins {
            self.global_env.define(name, Value::Builtin(name));
        }

        // Standard constants
        self.global_env.define("pi", Value::Float(std::f32::consts::PI));
    }

    pub fn eval_expr(&self, expr: &Expr<'t>, env: &mut Environment<'t>) -> Result<Value<'t>, String> {
        match expr {
            Expr::Bool(b) => Ok(Value::Bool(*b)),
            Expr::Integer(i) => Ok(Value::Integer(*i)),
            Expr::Float(f) => Ok(Value::Float(*f)),

            Expr::Var(key) => {
                if let Some(v) = env.get(&key) {
                    return Ok(v);
                }
                if let Some(v) = self.global_env.get(&key) {
                    return Ok(v);
                }
                if self.functions.contains_key(key) {
                    return Ok(Value::Function(key));
                }
                Err(format!("Undefined identifier: '{key}'"))
            }

            Expr::List(elements) => {
                let mut vals = Vec::with_capacity(elements.len());
                for (e, _) in elements {
                    vals.push(self.eval_expr(e, env)?);
                }
                Ok(Value::List(vals))
            }

            Expr::Tuple(fields) => {
                let mut map = HashMap::new();
                for (key, (val_expr, _)) in fields {
                    map.insert(*key, self.eval_expr(val_expr, env)?);
                }
                Ok(Value::Tuple(map))
            }

            Expr::Block(block) => self.eval_block(block, env),

            Expr::Closure { parameters, body, .. } => Ok(Value::Closure {
                parameters: parameters.clone(),
                body: body.0.clone(),
                captured_env: env.clone(),
            }),

            Expr::If { cond, then_branch, else_branch } => {
                let condition = self.eval_expr(&cond.0, env)?.as_bool()?;
                if condition {
                    self.eval_block(&then_branch.0, env)
                } else {
                    self.eval_block(&else_branch.0, env)
                }
            }

            Expr::Unary { op, expr } => {
                let val = self.eval_expr(&expr.0, env)?;
                match op {
                    UnaryOp::Neg => match val {
                        Value::Integer(i) => Ok(Value::Integer(-i)),
                        Value::Float(f) => Ok(Value::Float(-f)),
                        other => Err(format!("Cannot negate {other:?}")),
                    },
                    UnaryOp::Not => Ok(Value::Bool(!val.as_bool()?)),
                }
            }

            Expr::Binary { op, lhs, rhs } => match op {
                // Pipeline operator special case: lhs |> rhs(args...)
                BinaryOp::Pipe => {
                    let lhs_val = self.eval_expr(&lhs.0, env)?;
                    self.eval_pipe(lhs_val, &rhs.0, env)
                },
                BinaryOp::PipeMap => {
                    let lhs_val = self.eval_expr(&lhs.0, env)?;
                    let items = match lhs_val {
                        Value::List(items) => items,
                        other => return Err(format!("LHS of '|>>' must evaluate to a List, found {other:?}")),
                    };
                    Ok(Value::List(items.into_iter().map(|item| self.eval_pipe(item, &rhs.0, env)).try_collect()?))
                }
                _ => {
	                let left = self.eval_expr(&lhs.0, env)?;
	                let right = self.eval_expr(&rhs.0, env)?;

	                match op {
	                    BinaryOp::Add => match (left, right) {
	                        (Value::Integer(a), Value::Integer(b)) => Ok(Value::Integer(a + b)),
	                        (Value::Float(a), Value::Float(b)) => Ok(Value::Float(a + b)),
	                        (Value::Integer(a), Value::Float(b)) => Ok(Value::Float(a as f32 + b)),
	                        (Value::Float(a), Value::Integer(b)) => Ok(Value::Float(a + b as f32)),
	                        (l, r) => Err(format!("Cannot add {l:?} and {r:?}")),
	                    },
	                    BinaryOp::Sub => match (left, right) {
	                        (Value::Integer(a), Value::Integer(b)) => Ok(Value::Integer(a - b)),
	                        (Value::Float(a), Value::Float(b)) => Ok(Value::Float(a - b)),
	                        (Value::Integer(a), Value::Float(b)) => Ok(Value::Float(a as f32 - b)),
	                        (Value::Float(a), Value::Integer(b)) => Ok(Value::Float(a - b as f32)),
	                        (l, r) => Err(format!("Cannot subtract {l:?} and {r:?}")),
	                    },
	                    BinaryOp::Mul => match (left, right) {
	                        (Value::Integer(a), Value::Integer(b)) => Ok(Value::Integer(a * b)),
	                        (Value::Float(a), Value::Float(b)) => Ok(Value::Float(a * b)),
	                        (Value::Integer(a), Value::Float(b)) => Ok(Value::Float(a as f32 * b)),
	                        (Value::Float(a), Value::Integer(b)) => Ok(Value::Float(a * b as f32)),
	                        (l, r) => Err(format!("Cannot multiply {l:?} and {r:?}")),
	                    },
	                    BinaryOp::Div => {
	                        let r = right.as_float()?;
	                        if r == 0. {
	                            return Err("Division by zero".to_string());
	                        }
	                        Ok(Value::Float(left.as_float()? / r))
	                    }
	                    BinaryOp::Mod => match (left, right) {
	                        (Value::Integer(a), Value::Integer(b)) => Ok(Value::Integer(a % b)),
	                        (l, r) => Err(format!("Cannot mod {l:?} and {r:?}")),
	                    },
	                    BinaryOp::Eq => Ok(Value::Bool(left == right)),
	                    BinaryOp::NotEq => Ok(Value::Bool(left != right)),
	                    BinaryOp::Lt => Ok(Value::Bool(left.as_float()? < right.as_float()?)),
	                    BinaryOp::Lte => Ok(Value::Bool(left.as_float()? <= right.as_float()?)),
	                    BinaryOp::Gt => Ok(Value::Bool(left.as_float()? > right.as_float()?)),
	                    BinaryOp::Gte => Ok(Value::Bool(left.as_float()? >= right.as_float()?)),
	                    BinaryOp::And => Ok(Value::Bool(left.as_bool()? && right.as_bool()?)),
	                    BinaryOp::Or => Ok(Value::Bool(left.as_bool()? || right.as_bool()?)),
	                    BinaryOp::Pipe | BinaryOp::PipeMap => unreachable!(),
	                }
                }
            },

            Expr::Call { callee, args } => {
                let target = self.eval_expr(&callee.0, env)?;
                let evaluated_args = self.eval_args(args, env)?;
                self.invoke_callable(target, evaluated_args)
            },

            Expr::FieldAccess { base, field } => {
                let base_val = self.eval_expr(&base.0, env)?;
                match base_val {
                    Value::Tuple(map) => {
                        map.get(field)
                            .cloned()
                            .ok_or_else(|| {
                                let available = map.keys().cloned().collect::<Vec<_>>().join(", ");
                                format!(
                                    "Field '{}' does not exist on tuple. Available fields: [{}]",
                                    field, available
                                )
                            })
                    }
                    other => Err(format!(
                        "Cannot access field '{}' on non-tuple value of type {:?}",
                        field, other
                    )),
                }
            },
        }
    }

    fn eval_args(&self, args: &[Arg<'t>], env: &mut Environment<'t>) -> Result<Vec<(Option<&'t str>, Value<'t>)>, String> {
        args.into_iter().map(|arg| Ok((arg.name, self.eval_expr(&arg.value.0, env)?))).try_collect()
    }

    fn eval_block(&self, block: &Block<'t>, env: &mut Environment<'t>) -> Result<Value<'t>, String> {
        env.push_scope();
        for stmt in &block.statements {
            match stmt {
                Statement::Binding { name, value } => {
                    let val = self.eval_expr(&value.0, env)?;
                    env.define(name, val);
                }
                Statement::Expr(e) => {
                    self.eval_expr(&e.0, env)?;
                }
            }
        }
        let result = self.eval_expr(&block.result.0, env)?;
        env.pop_scope();
        Ok(result)
    }

    fn eval_pipe(&self, lhs: Value<'t>, rhs: &Expr<'t>, env: &mut Environment<'t>) -> Result<Value<'t>, String> {
        match rhs {
            Expr::Call { callee, args } => {
                let target = self.eval_expr(&callee.0, env)?;
                let mut evaluated_args = vec![(None, lhs)];
                evaluated_args.extend(self.eval_args(args, env)?);
                self.invoke_callable(target, evaluated_args)
            }
            _ => {
                let target = self.eval_expr(rhs, env)?;
                self.invoke_callable(target, vec![(None, lhs)])
            }
        }
    }

    pub fn invoke_callable(
        &self,
        callable: Value<'t>,
        args: Vec<(Option<&'t str>, Value<'t>)>,
    ) -> Result<Value<'t>, String> {
        match callable {
            Value::Closure { parameters, body, mut captured_env } => {
                captured_env.push_scope();
                self.bind_parameters(&parameters, &args, &mut captured_env)?;
                let res = self.eval_block(&body, &mut captured_env);
                captured_env.pop_scope();
                res
            }

            Value::Function(name) => {
                let func = self.functions.get(&name).ok_or_else(|| {
                    format!("User function '{name}' not found")
                })?;
                let mut call_env = self.global_env.clone();
                call_env.push_scope();
                self.bind_parameters(&func.parameters, &args, &mut call_env).map_err(|s| format!("{name}: {s}"))?;
                let res = self.eval_block(&func.body.0, &mut call_env);
                call_env.pop_scope();
                res
            }

            Value::Builtin(name) => self.dispatch_builtin(&name, args),

            other => Err(format!("Value is not callable: {other:?} {args:?}")),
        }
    }

    fn bind_parameters(&self, parameters: &[Parameter<'t>], args: &[(Option<&'t str>, Value<'t>)], env: &mut Environment<'t>) -> Result<(), String> {
        let mut positional_idx = 0;
        let mut bound = vec![false; parameters.len()];

        // 1. Bind named arguments
        for (id, val) in args {
            if let Some(id) = id {
                if let Some(idx) = parameters.iter().position(|p| &p.name == id) {
                    env.define(id, val.clone());
                    bound[idx] = true;
                } else {
                    return Err(format!("Unknown named parameter '{id}'"));
                }
            }
        }

        // 2. Bind positional arguments
        for (id, val) in args {
            if id.is_none() {
                while positional_idx < parameters.len() && bound[positional_idx] {
                    positional_idx += 1;
                }
                if positional_idx < parameters.len() {
                    env.define(parameters[positional_idx].name, val.clone());
                    bound[positional_idx] = true;
                    positional_idx += 1;
                } else {
                    return Err("Too many positional arguments provided".to_string());
                }
            }
        }

        // 3. Fallback to default parameter values
        for (idx, p) in parameters.iter().enumerate() {
            if !bound[idx] {
                if let Some((default_expr, _)) = &p.default {
                    let default_val = self.eval_expr(default_expr, env)?;
                    env.define(p.name, default_val);
                } else {
                    return Err(format!("Missing required parameter '{}'", p.name));
                }
            }
        }

        Ok(())
    }

    fn dispatch_builtin(&self, name: &'t str, args: Vec<(Option<&'t str>, Value<'t>)>) -> Result<Value<'t>, String> {
    	let mut args = Args::new(args);
        let result = match name {
            "sin" => Value::Float(args.get::<f32>("x", 0)?.sin()),
            "cos" => Value::Float(args.get::<f32>("x", 0)?.cos()),
            "sqrt" => Value::Float(args.get::<f32>("x", 0)?.sqrt()),
            "abs" => Value::Float(args.get::<f32>("x", 0)?.abs()),
            "int" => Value::Integer(args.get::<f32>("x", 0)? as i64),

            "range" => Value::List(
            	(args.get::<i64>("start", 0)?..args.get::<i64>("end", 1)?).into_iter().map(|i| Value::Integer(i)).collect()
            ),

            "place" => Value::Surface(Rc::new(
            	args.get::<Rc<Surface>>("model", 0)?
             		.transformed(&args.get::<Frame>("on", 1)?.to_mat4())
            )),

            "spline" => Value::Spline(Rc::new(Spline(args.get("points", 0)?))),
            "eval_frame" => {
            	let f = args.get::<Rc<Spline>>("spline", 0)?.eval_frame(args.get("t", 1)?);
              	let to_vec3 = |p: [f32; 3]| -> Value {
                    let mut m = HashMap::new();
                    m.insert("x", Value::Float(p[0]));
                    m.insert("y", Value::Float(p[1]));
                    m.insert("z", Value::Float(p[2]));
                    Value::Tuple(m)
                };

                let mut frame = HashMap::new();
                frame.insert("position", to_vec3(f.position));
                frame.insert("tangent", to_vec3(f.tangent));
                frame.insert("normal", to_vec3(f.normal));
                frame.insert("binormal", to_vec3(f.binormal));
                frame.insert("scale", to_vec3(f.scale));
                Value::Tuple(frame)
            }

            "combine" => {
            	let combined = Surface::combine(args.get::<Vec<Rc<Surface>>>("surfaces", 0)?.iter().map(|v| v.as_ref()));
                println!("  Combined sub-meshes into {} vertices, {} triangles",
                	combined.positions.len(), combined.indices.len());
                Value::Surface(Rc::new(combined))
            },

            "rand" => {
	            let seed = args.get_or::<u64>("seed", 0, 0);
	            let [x, y, z] = [(1,"x"),(2,"y"),(3,"z")].map(|(i,a)| args.get_or::<i64>(a, i, 0));

	            #[inline]
	            fn hash_coords(seed: u64, x: i64, y: i64, z: i64) -> f64 {
	                // 64-bit primes for coordinate mixing
	                const P1: u64 = 0x9e3779b97f4a7c15;
	                const P2: u64 = 0xbf58476d1ce4e5b9;
	                const P3: u64 = 0x94d049bb133111eb;
	                const P4: u64 = 0xbf58476d1ce4e5b9;

	                let mut h = seed.wrapping_mul(P1);
	                h ^= (x as u64).wrapping_mul(P2);
	                h = (h ^ (h >> 30)).wrapping_mul(P3);
	                h ^= (y as u64).wrapping_mul(P4);
	                h = (h ^ (h >> 27)).wrapping_mul(P1);
	                h ^= (z as u64).wrapping_mul(P2);
	                h = (h ^ (h >> 31)).wrapping_mul(P3);
	                h ^= h >> 33;

	                (h >> 11) as f64 / ((1u64 << 53) as f64) // [0.0, 1.0)
	            }
				Value::Float(hash_coords(seed, x, y, z) as f32)
            }

            "grid_mesh" => {
                // Resolves u_samples, v_samples, and eval_point closure
                let u_samples = args.get_or("u_samples", 0, 4);
                let v_samples = args.get_or("v_samples", 1, 4);
                let eval_point = args.get::<Value>("eval_point", 2)?;
                let mut positions = Vec::new();
                let mut colors = Vec::new();
                let mut grid_idx = vec![vec![0u32; v_samples + 1]; u_samples + 1];

                let eps_sq = 1e-8;

                for i in 0..=u_samples {
                    let u = i as f32 / u_samples as f32;
                    let mut row_anchor: Option<(u32, [f32; 3])> = None;

                    for j in 0..=v_samples {
                        let v = j as f32 / v_samples as f32;
                        let pt = self.invoke_callable(
                            eval_point.clone(),
                            vec![(Some("u"), Value::Float(u)), (Some("v"), Value::Float(v))],
                        )?;

                        let p = if let Value::Tuple(map) = pt {
                            let position = <[f32; 3]>::from_value(map.get("position").unwrap()).unwrap();
                            let color = <[f32; 3]>::from_value(map.get("color").unwrap()).unwrap();
                            (position, color)
                        } else {
                        	return Err(format!("eval_point must return {{position: {{x, y, z}}, color: {{r, g, b}}}}, found {pt:?}"));
                        };

                        // Detect collapsed edges (e.g. apex tip at u=1.0 or base at u=0.0)
                        let mut deduplicated_id = None;
                        if let Some((anchor_id, anchor_pt)) = row_anchor {
                            let dx = p.0[0] - anchor_pt[0];
                            let dy = p.0[1] - anchor_pt[1];
                            let dz = p.0[2] - anchor_pt[2];
                            if (dx * dx + dy * dy + dz * dz) < eps_sq {
                                deduplicated_id = Some(anchor_id);
                            }
                        }

                        let v_id = match deduplicated_id {
                            Some(id) => id,
                            None => {
                                let new_id = positions.len() as u32;
                                positions.push(p.0);
                                colors.push(p.1);
                                if row_anchor.is_none() {
                                    row_anchor = Some((new_id, p.0));
                                }
                                new_id
                            }
                        };

                        grid_idx[i][j] = v_id;
                    }
                }

                // 2. Triangulate cells using shortest-diagonal Delaunay split and fan collapse
                let mut indices: Vec<[u32; 3]> = Vec::new();

                for i in 0..u_samples {
                    for j in 0..v_samples {
                        let v00 = grid_idx[i][j];
                        let v10 = grid_idx[i + 1][j];
                        let v11 = grid_idx[i + 1][j + 1];
                        let v01 = grid_idx[i][j + 1];

                        // Case A: Tip collapsed (top edge is a single point)
                        if v10 == v11 {
                            if v00 != v10 && v01 != v10 && v00 != v01 {
                                indices.push([v00, v10, v01]);
                            }
                            continue;
                        }

                        // Case B: Base collapsed (bottom edge is a single point)
                        if v00 == v01 {
                            if v00 != v10 && v00 != v11 && v10 != v11 {
                                indices.push([v00, v10, v11]);
                            }
                            continue;
                        }

                        // Case C: Standard quad cell -> choose diagonal minimizing 3D chord length
                        let p00 = positions[v00 as usize];
                        let p10 = positions[v10 as usize];
                        let p11 = positions[v11 as usize];
                        let p01 = positions[v01 as usize];

                        let dist_diag1_sq = {
                            let dx = p00[0] - p11[0];
                            let dy = p00[1] - p11[1];
                            let dz = p00[2] - p11[2];
                            dx * dx + dy * dy + dz * dz
                        };

                        let dist_diag2_sq = {
                            let dx = p10[0] - p01[0];
                            let dy = p10[1] - p01[1];
                            let dz = p10[2] - p01[2];
                            dx * dx + dy * dy + dz * dz
                        };

                        if dist_diag1_sq <= dist_diag2_sq {
                            // Split (v00 -> v11): creates triangles (v00, v10, v11) and (v00, v11, v01)
                            indices.push([v00, v10, v11]);
                            indices.push([v00, v11, v01]);
                        } else {
                            // Split (v10 -> v01): creates triangles (v00, v10, v01) and (v10, v11, v01)
                            indices.push([v00, v10, v01]);
                            indices.push([v10, v11, v01]);
                        }
                    }
                }

                println!(
                    "  GridMesh generated: {} vertices, {} triangles",
                    positions.len(),
                    indices.len()
                );
                Value::Surface(Rc::new(Surface {
                    positions,
                    colors,
                    indices,
                }))
            },
            _ => {
                panic!("Undefined builtin call {name}");
                //Value::Nil
            }
        };
        args.check_exhausted(name)?;
        Ok(result)
    }
}
