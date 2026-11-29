pub type Spanned<T> = (T, chumsky::span::SimpleSpan);

#[derive(Debug, Clone, PartialEq)]
pub enum Type<'t> {
    List(Box<Type<'t>>),
    Tuple(Vec<(&'t str, Type<'t>)>),
    Function {
        parameter_types: Vec<Type<'t>>,
        return_type: Box<Type<'t>>,
    },
    Bool,
    Integer,
    Float,
    Vec3,
    Spline,
    Surface,
    Volume,
    Frame,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BinaryOp {
    // Pipeline
    Pipe,       // |>
    PipeMap,    // |>>

    // Logical
    Or,         // ||
    And,        // &&

    // Comparison
    Eq,         // ==
    NotEq,      // !=
    Lt,         // <
    Lte,        // <=
    Gt,         // >
    Gte,        // >=

    // Arithmetic
    Add,        // +
    Sub,        // -
    Mul,        // *
    Div,        // /
    Mod,        // %
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UnaryOp {
    Neg,        // -
    Not,        // !
}

#[derive(Debug, Clone, PartialEq)]
pub enum Expr<'t> {
    Bool(bool),
    Integer(i64),
    Float(f32),
    List(Vec<Spanned<Expr<'t>>>),
    Tuple(Vec<(&'t str, Spanned<Expr<'t>>)>),
    Var(&'t str),
    Block(Block<'t>),
    Call {
        callee: Box<Spanned<Expr<'t>>>,
        args: Vec<Arg<'t>>,
    },
    If {
        cond: Box<Spanned<Expr<'t>>>,
        then_branch: Spanned<Block<'t>>,
        else_branch: Spanned<Block<'t>>,
    },
    Closure {
        parameters: Vec<Parameter<'t>>,
        return_type: Option<Spanned<Type<'t>>>,
        body: Spanned<Block<'t>>,
    },
    Unary {
        op: UnaryOp,
        expr: Box<Spanned<Expr<'t>>>,
    },
    Binary {
        op: BinaryOp,
        lhs: Box<Spanned<Expr<'t>>>,
        rhs: Box<Spanned<Expr<'t>>>,
    },
    FieldAccess {
        base: Box<Spanned<Expr<'t>>>,
        field: &'t str,
    },
}

#[derive(Debug, Clone, PartialEq)]
pub struct Arg<'t> {
    pub name: Option<&'t str>,
    pub value: Spanned<Expr<'t>>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Statement<'t> {
    Binding {
        name: &'t str,
        value: Spanned<Expr<'t>>,
    },
    Expr(Spanned<Expr<'t>>),
}

#[derive(Debug, Clone, PartialEq)]
pub struct Block<'t> {
    pub statements: Vec<Statement<'t>>,
    pub result: Box<Spanned<Expr<'t>>>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Parameter<'t> {
    pub name: &'t str,
    pub ty: Spanned<Type<'t>>,
    pub default: Option<Spanned<Expr<'t>>>,
}

#[derive(Debug)]
pub struct Function<'t> {
    pub name: &'t str,
    pub parameters: Vec<Parameter<'t>>,
    pub return_type: Spanned<Type<'t>>,
    pub body: Spanned<Block<'t>>,
}

#[derive(Debug)]
pub struct Module<'t> {
    pub functions: Vec<Function<'t>>,
}
	