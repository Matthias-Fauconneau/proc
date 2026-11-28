use chumsky::{prelude::*, extra::Err};
use crate::ast::*;

pub fn parser<'t>() -> impl Parser<'t, &'t str, Module<'t>, Err<Rich<'t, char>>> {
	let comment = just("--")
	    .then(any().and_is(text::newline().not()).repeated())
	    .ignored();

    let ws = choice((
        text::whitespace().at_least(1).ignored(),
        comment,
    )).repeated().ignored();

    let id = text::ident();

    let ty = recursive(|ty: Recursive<chumsky::recursive::Direct<'t, '_, &'t str, Type, Err<Rich<'t, char>>>>| {
        let list_ty = ty.clone()
            .padded_by(ws)
            .delimited_by(just('['), just(']'))
            .map(|t| Type::List(Box::new(t)));

        let field = id
            .padded_by(ws)
            .then_ignore(just(':'))
            .then(ty.clone().map_with(|t, e| (t, e.span())).padded_by(ws))
            .map(|(name, (field_ty, _))| (name, field_ty));

        let tuple_ty = field
            .separated_by(just(','))
            .allow_trailing()
            .collect::<Vec<_>>()
            .delimited_by(just('{'), just('}'))
            .map(Type::Tuple);

        let primitive_ty = choice((
            text::keyword("bool").to(Type::Bool),
            text::keyword("int").to(Type::Integer),
            text::keyword("float").to(Type::Float),
            text::keyword("spline").to(Type::Spline),
            text::keyword("surface").to(Type::Surface),
            text::keyword("volume").to(Type::Volume),
            text::keyword("placement").to(Type::Placement),
        ));

        choice((list_ty, tuple_ty, primitive_ty))
    });

    let block = recursive(|block| {
        let expr = recursive(|expr| {
            let literal = choice((
                text::keyword("true").to(Expr::Bool(true)),
                text::keyword("false").to(Expr::Bool(false)),
                text::int(10)
                    .then(just('.').then(text::digits(10)))
                    .to_slice()
                    .map(|s: &str| Expr::Float(s.parse::<f64>().unwrap())),
                text::int(10)
                    .to_slice()
                    .map(|s: &str| Expr::Integer(s.parse::<i64>().unwrap())),
            ));

            let list_lit = expr
                .clone()
                .padded_by(ws)
                .separated_by(just(','))
                .allow_trailing()
                .collect::<Vec<_>>()
                .delimited_by(just('['), just(']'))
                .map(Expr::List);

            let tuple_field = id
                .padded_by(ws)
                .then_ignore(just(':'))
                .then(expr.clone().padded_by(ws));

            let tuple_lit = tuple_field
                .separated_by(just(','))
                .allow_trailing()
                .collect::<Vec<_>>()
                .delimited_by(just('{'), just('}'))
                .map(Expr::Tuple);

            let arg = id
                .then_ignore(just(':').padded_by(ws))
                .or_not()
                .then(expr.clone().padded_by(ws))
                .map(|(name, value)| Arg { name, value });

            let call_or_var = id
                .then(
                    arg.separated_by(just(','))
                        .allow_trailing()
                        .collect::<Vec<_>>()
                        .delimited_by(just('('), just(')'))
                        .or_not(),
                )
                .map(|(callee, args_opt)| match args_opt {
                    Some(args) => Expr::Call { callee, args },
                    None => Expr::Var(callee),
                });

            let if_expr = recursive(|if_parser| {
                text::keyword("if")
                    .ignore_then(expr.clone().padded_by(ws))
                    .then(block.clone().padded_by(ws))
                    .then_ignore(text::keyword("else").padded_by(ws))
                    .then(choice((
                        block.clone().padded_by(ws),
                        if_parser.map_with(|elif_expr, e| {
                            let span = e.span();
                            (
                                Block {
                                    statements: Vec::new(),
                                    result: Box::new((elif_expr, span)),
                                },
                                span,
                            )
                        }),
                    )))
                    .map(|((cond, then_branch), else_branch)| Expr::If {
                        cond: Box::new(cond),
                        then_branch,
                        else_branch,
                    })
            });

            choice((
                if_expr,
                literal,
                list_lit,
                tuple_lit,
                call_or_var,
                block.map(|(b, _)| Expr::Block(b)),
            ))
            .map_with(|e, extra| (e, extra.span()))
        });

        let binding = id
            .padded_by(ws)
            .then_ignore(just('='))
            .then(expr.clone().padded_by(ws))
            .then_ignore(just(';'))
            .map(|(name, value)| Statement::Binding { name, value });

        let expr_stmt = expr
            .clone()
            .padded_by(ws)
            .then_ignore(just(';'))
            .map(Statement::Expr);

        let stmt = choice((binding, expr_stmt));

        stmt.repeated()
        	.collect::<Vec<_>>()
            .then(expr.padded_by(ws))
            .delimited_by(just('{'), just('}'))
            .map(|(statements, result)| Block {
                statements,
                result: Box::new(result),
            })
            .map_with(|b, extra| (b, extra.span()))
    });

    let expr = block.clone().map(|(b, _)| (Expr::Block(b.clone()), b.result.1));

    let param = id
        .padded_by(ws)
        .then_ignore(just(':'))
        .then(ty.clone().map_with(|t, e| (t, e.span())).padded_by(ws))
        .then(just('=').ignore_then(expr.padded_by(ws)).or_not())
        .map(|((name, ty), default)| Param { name, ty, default });

    let fn_decl = text::keyword("fn")
        .ignore_then(id.padded_by(ws))
        .then(
            param
                .separated_by(just(','))
                .allow_trailing()
                .collect::<Vec<_>>()
                .delimited_by(just('('), just(')'))
                .padded_by(ws),
        )
        .then_ignore(just("->").padded_by(ws))
        .then(ty.map_with(|t, e| (t, e.span())).padded_by(ws))
        .then(block.padded_by(ws))
        .map(|(((name, params), return_type), body)| Function {
            name,
            params,
            return_type,
            body,
        });

    fn_decl
        .padded_by(ws)
        .repeated()
        .collect::<Vec<_>>()
        .then_ignore(end())
        .map(|functions| Module { functions })
}
