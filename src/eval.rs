use std::collections::HashMap;
use std::rc::Rc;
use crate::ast::*;

#[derive(Debug, Clone, PartialEq)]
pub enum Value<'t> {
    Nil,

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
    Float(f64),

    //Spline(Rc<SplineData>),
    Surface(Rc<Surface>),
    //Volume(Rc<VolumeData>),
}

/*#[derive(Debug, Clone, PartialEq)]
pub struct SplineData {
    pub points: Vec<[f64; 3]>,
    pub degree: usize,
}*/

#[derive(Debug, Clone, PartialEq)]
pub struct Surface {
    pub vertices: Vec<[f64; 3]>,
    pub indices: Vec<[u32; 3]>,
}

/*#[derive(Debug, Clone, PartialEq)]
pub struct VolumeData {
    pub tag: String,
    pub children: Vec<Rc<VolumeData>>,
}*/

impl Value<'_> {
    pub fn as_float(&self) -> Result<f64, String> {
        match self {
            Value::Float(f) => Ok(*f),
            Value::Integer(i) => Ok(*i as f64),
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
            "abs", "sin",
            "grid_mesh",
        ];

        for name in builtins {
            self.global_env.define(name, Value::Builtin(name));
        }

        // Standard constants
        self.global_env.define("pi", Value::Float(std::f64::consts::PI));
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
                    map.insert(key.clone(), self.eval_expr(val_expr, env)?);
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

            Expr::Binary { op, lhs, rhs } => {
                // Pipeline operator special case: lhs |> rhs(args...)
                if *op == BinaryOp::Pipe {
                    let lhs_val = self.eval_expr(&lhs.0, env)?;
                    return self.eval_pipe(lhs_val, &rhs.0, env);
                }

                let left = self.eval_expr(&lhs.0, env)?;
                let right = self.eval_expr(&rhs.0, env)?;

                match op {
                    BinaryOp::Add => match (left, right) {
                        (Value::Integer(a), Value::Integer(b)) => Ok(Value::Integer(a + b)),
                        (Value::Float(a), Value::Float(b)) => Ok(Value::Float(a + b)),
                        (Value::Integer(a), Value::Float(b)) => Ok(Value::Float(a as f64 + b)),
                        (Value::Float(a), Value::Integer(b)) => Ok(Value::Float(a + b as f64)),
                        (l, r) => Err(format!("Cannot add {l:?} and {r:?}")),
                    },
                    BinaryOp::Sub => match (left, right) {
                        (Value::Integer(a), Value::Integer(b)) => Ok(Value::Integer(a - b)),
                        (Value::Float(a), Value::Float(b)) => Ok(Value::Float(a - b)),
                        (Value::Integer(a), Value::Float(b)) => Ok(Value::Float(a as f64 - b)),
                        (Value::Float(a), Value::Integer(b)) => Ok(Value::Float(a - b as f64)),
                        (l, r) => Err(format!("Cannot subtract {l:?} and {r:?}")),
                    },
                    BinaryOp::Mul => match (left, right) {
                        (Value::Integer(a), Value::Integer(b)) => Ok(Value::Integer(a * b)),
                        (Value::Float(a), Value::Float(b)) => Ok(Value::Float(a * b)),
                        (Value::Integer(a), Value::Float(b)) => Ok(Value::Float(a as f64 * b)),
                        (Value::Float(a), Value::Integer(b)) => Ok(Value::Float(a * b as f64)),
                        (l, r) => Err(format!("Cannot multiply {l:?} and {r:?}")),
                    },
                    BinaryOp::Div => {
                        let r = right.as_float()?;
                        if r == 0.0 {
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
                    BinaryOp::Pipe => unreachable!(),
                }
            }

            Expr::Call { callee, args } => {
                let target = self.eval_expr(&Expr::Var(callee), env)?;
                let evaluated_args = self.eval_args(args, env)?;
                self.invoke_callable(target, evaluated_args)
            }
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
                let target = self.eval_expr(&Expr::Var(callee), env)?;
                let mut evaluated_args = vec![(None, lhs)];
                evaluated_args.extend(self.eval_args(args, env)?);
                self.invoke_callable(target, evaluated_args)
            }
            Expr::Var(_) => {
                let target = self.eval_expr(rhs, env)?;
                self.invoke_callable(target, vec![(None, lhs)])
            }
            other => Err(format!("Right-hand side of '|>' must be callable, found {other:?}")),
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

            Value::Function(fn_name) => {
                let func = self.functions.get(&fn_name).ok_or_else(|| {
                    format!("User function '{fn_name}' not found")
                })?;
                let mut call_env = self.global_env.clone();
                call_env.push_scope();
                self.bind_parameters(&func.parameters, &args, &mut call_env)?;
                let res = self.eval_block(&func.body.0, &mut call_env);
                call_env.pop_scope();
                res
            }

            Value::Builtin(name) => self.dispatch_builtin(&name, args),

            other => Err(format!("Value is not callable: {other:?}")),
        }
    }

    fn bind_parameters(&self, parameters: &[Parameter<'t>], args: &[(Option<&'t str>, Value<'t>)], env: &mut Environment<'t>) -> Result<(), String> {
        let mut positional_idx = 0;
        let mut bound = vec![false; parameters.len()];

        // 1. Bind named arguments
        for (label, val) in args {
            if let Some(l) = label {
                if let Some(idx) = parameters.iter().position(|p| &p.name == l) {
                    env.define(l.clone(), val.clone());
                    bound[idx] = true;
                } else {
                    return Err(format!("Unknown named parameter '{l}'"));
                }
            }
        }

        // 2. Bind positional arguments
        for (label, val) in args {
            if label.is_none() {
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
        match name {
            "sin" => Ok(Value::Float(args[0].1.as_float()?.sin())),
            "cos" => Ok(Value::Float(args[0].1.as_float()?.cos())),
            "abs" => Ok(Value::Float(args[0].1.as_float()?.abs())),
            "grid_mesh" => {
                // Resolves u_samples, v_samples, and eval_point closure
                let mut u_samples = 8;
                let mut v_samples = 4;
                let mut eval_point = None;

                for (label, val) in args {
                    match (label.as_deref(), val) {
                        (Some("u_samples"), v) => u_samples = v.as_int()? as usize,
                        (Some("v_samples"), v) => v_samples = v.as_int()? as usize,
                        (Some("eval_point"), v) => eval_point = Some(v),
                        (None, v) if eval_point.is_none() => eval_point = Some(v),
                        _ => {}
                    }
                }

                let eval_fn = eval_point.ok_or("`grid_mesh` requires 'eval_point'")?;
                let mut vertices = Vec::new();
                let mut grid_idx = vec![vec![0u32; v_samples + 1]; u_samples + 1];

                let eps_sq = 1e-8;

                for i in 0..=u_samples {
                    let u = i as f64 / u_samples as f64;
                    let mut row_anchor: Option<(u32, [f64; 3])> = None;

                    for j in 0..=v_samples {
                        let v = (j as f64 / v_samples as f64) * 2.0 - 1.0;
                        let pt = self.invoke_callable(
                            eval_fn.clone(),
                            vec![(Some("u"), Value::Float(u)), (Some("v"), Value::Float(v))],
                        )?;

                        let p = if let Value::Tuple(map) = pt {
                            let x = map.get("x").and_then(|v| v.as_float().ok()).unwrap();
                            let y = map.get("y").and_then(|v| v.as_float().ok()).unwrap();
                            let z = map.get("z").and_then(|v| v.as_float().ok()).unwrap();
                            [x, y, z]
                        } else {
                        	return Err(format!("eval_point must return {{x, y, z}}, found {pt:?}"));
                        };

                        // Detect collapsed edges (e.g. apex tip at u=1.0 or base at u=0.0)
                        let mut deduplicated_id = None;
                        if let Some((anchor_id, anchor_pt)) = row_anchor {
                            let dx = p[0] - anchor_pt[0];
                            let dy = p[1] - anchor_pt[1];
                            let dz = p[2] - anchor_pt[2];
                            if (dx * dx + dy * dy + dz * dz) < eps_sq {
                                deduplicated_id = Some(anchor_id);
                            }
                        }

                        let v_id = match deduplicated_id {
                            Some(id) => id,
                            None => {
                                let new_id = vertices.len() as u32;
                                vertices.push(p);
                                if row_anchor.is_none() {
                                    row_anchor = Some((new_id, p));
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
                        let p00 = vertices[v00 as usize];
                        let p10 = vertices[v10 as usize];
                        let p11 = vertices[v11 as usize];
                        let p01 = vertices[v01 as usize];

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
                    "  [Kernel] GridMesh generated: {} vertices, {} triangles",
                    vertices.len(),
                    indices.len()
                );
                Ok(Value::Surface(Rc::new(Surface {
                    vertices,
                    indices,
                })))
            }
            _ => {
                println!("  [Kernel Builtin Call] {name}({} args)", args.len());
                Ok(Value::Nil)
            }
        }
    }
}
