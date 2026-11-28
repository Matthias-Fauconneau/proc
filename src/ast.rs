pub type Spanned<T> = (T, chumsky::span::SimpleSpan);

#[derive(Debug, Clone, PartialEq)]
pub enum Type<'t> {
    Bool,
    Integer,
    Float,
    List(Box<Type<'t>>),
    Tuple(Vec<(&'t str, Type<'t>)>),
    Spline,
    Surface,
    Volume,
    Placement,
}

#[derive(Debug, Clone)]
pub enum Expr<'t> {
    Bool(bool),
    Integer(i64),
    Float(f64),
    List(Vec<Spanned<Expr<'t>>>),
    Tuple(Vec<(&'t str, Spanned<Expr<'t>>)>),
    Var(&'t str),
    Block(Block<'t>),
    Call {
        callee: &'t str,
        args: Vec<Arg<'t>>,
    },
    If {
        cond: Box<Spanned<Expr<'t>>>,
        then_branch: Spanned<Block<'t>>,
        else_branch: Spanned<Block<'t>>,
    },
}

#[derive(Debug, Clone)]
pub struct Arg<'t> {
    pub name: Option<&'t str>,
    pub value: Spanned<Expr<'t>>,
}

#[derive(Debug, Clone)]
pub enum Statement<'t> {
    Binding {
        name: &'t str,
        value: Spanned<Expr<'t>>,
    },
    Expr(Spanned<Expr<'t>>),
}

#[derive(Debug, Clone)]
pub struct Block<'t> {
    pub statements: Vec<Statement<'t>>,
    pub result: Box<Spanned<Expr<'t>>>,
}

#[derive(Debug)]
pub struct Param<'t> {
    pub name: &'t str,
    pub ty: Spanned<Type<'t>>,
    pub default: Option<Spanned<Expr<'t>>>,
}

#[derive(Debug)]
pub struct Function<'t> {
    pub name: &'t str,
    pub params: Vec<Param<'t>>,
    pub return_type: Spanned<Type<'t>>,
    pub body: Spanned<Block<'t>>,
}

#[derive(Debug)]
pub struct Module<'t> {
    pub functions: Vec<Function<'t>>,
}
