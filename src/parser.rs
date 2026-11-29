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

        let field = id.clone()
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
            text::keyword("vec3").to(Type::Vec3),
            text::keyword("spline").to(Type::Spline),
            text::keyword("surface").to(Type::Surface),
            text::keyword("volume").to(Type::Volume),
            text::keyword("frame").to(Type::Frame),
        ));

        let fn_ty = text::keyword("fn")
            .ignore_then(
                ty.clone()
                    .separated_by(just(','))
                    .allow_trailing()
                    .collect::<Vec<_>>()
                    .delimited_by(just('('), just(')'))
                    .padded_by(ws.clone()),
            )
            .then_ignore(just("->").padded_by(ws.clone()))
            .then(ty.clone().map(Box::new))
            .map(|(parameter_types, return_type)| Type::Function {
                parameter_types,
                return_type,
            });

        choice((list_ty, tuple_ty, primitive_ty, fn_ty))
    });

    let expr = recursive(|expr| {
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

	    let block = stmt.repeated()
	    	.collect::<Vec<_>>()
	        .then(expr.clone().padded_by(ws))
	        .delimited_by(just('{'), just('}'))
	        .map(|(statements, result)| Block {
	            statements,
	            result: Box::new(result),
	        })
	        .map_with(|b, extra| (b, extra.span()))
			.boxed();

        let literal = choice((
            text::keyword("true").to(Expr::Bool(true)),
            text::keyword("false").to(Expr::Bool(false)),
            text::int(10)
	            .then(just('.'))
	            .then(text::digits(10).or_not())
                .to_slice()
                .map(|s: &str| Expr::Float(s.parse::<f32>().unwrap())),
            text::int(10)
                .to_slice()
                .map(|s: &str| Expr::Integer(s.parse::<i64>().unwrap())),
        ));

        let list_expr = expr
            .clone()
            .padded_by(ws)
            .separated_by(just(',').padded_by(ws))
            .allow_trailing()
            .collect::<Vec<_>>()
            .delimited_by(just('['), just(']'))
            .map(Expr::List);

        let tuple_field = id
            .padded_by(ws)
            .then_ignore(just(':'))
            .then(expr.clone().padded_by(ws));

        let tuple_expr = tuple_field
            .separated_by(just(','))
            .allow_trailing()
            .collect::<Vec<_>>()
            .delimited_by(just('{'), just('}'))
            .map(Expr::Tuple);

        // 1. Explicitly named argument: `foo: <expr>`
        let named_arg = id
        	.padded_by(ws.clone())
            .then_ignore(just(':').padded_by(ws.clone()))
            .then(expr.clone().padded_by(ws.clone()))
            .map(|(name, value)| Arg {
                name: Some(name),
                value,
            });

        // 2. Positional argument: `<expr>`
        let positional_arg = expr
            .clone()
            .padded_by(ws.clone())
            .map(|value| Arg {
                name: None,
                value,
            });

        // Put `named_arg` first so `ident :` is matched before falling back to `expr`
        let single_arg = choice((named_arg, positional_arg));

        // Comma-separated list with optional trailing comma
        let arg_list = single_arg
            .separated_by(just(',').padded_by(ws.clone()))
            .allow_trailing()
            .collect::<Vec<_/*(Option<Spanned<String>>, Spanned<Expr>)*/>>();

        let var = id.map(|id| Expr::Var(id));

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

        let parameter = id
            .padded_by(ws.clone())
            .then_ignore(just(':').padded_by(ws.clone()))
            .then(ty.clone().map_with(|t, e| (t, e.span())).padded_by(ws.clone()))
            .then(
                just('=')
                    .padded_by(ws.clone())
                    .ignore_then(expr.clone().padded_by(ws.clone()))
                    .or_not(),
            )
            .map(|((name, ty), default)| Parameter { name, ty, default });

        let closure = text::keyword("fn")
            .ignore_then(
                parameter
		            .padded_by(ws.clone())
		            .separated_by(just(',').padded_by(ws.clone()))
		            .allow_trailing()
		            .collect::<Vec<_>>()
		            .delimited_by(just('(').padded_by(ws.clone()), just(')').padded_by(ws.clone()))
            )
            .then(
                just("->")
                    .padded_by(ws.clone())
                    .ignore_then(ty.clone().map_with(|t, e| (t, e.span())))
                    .padded_by(ws.clone())
                    .or_not(),
            )
            .then(block.clone().padded_by(ws.clone()))
            .map(|((parameters, return_type), body)| Expr::Closure {
                parameters,
                return_type,
                body,
            });

        // Parenthesized sub-expressions: ( expr )
        let parenthesized = expr
            .clone()
            .padded_by(ws.clone())
            .delimited_by(just('('), just(')'))
            .map(|(e, _)| e);

        #[derive(Debug, Clone)]
        enum PostfixOp<'t> {
            Call(Vec<Arg<'t>>),
            Field(&'t str),
        }

        let atom = choice((
	        literal,
	        tuple_expr,
			list_expr,
            closure,
            if_expr,
            var,
            parenthesized,
            block.map(|(b, _)| Expr::Block(b)),
        ))
        .map_with(|e, extra| (e, extra.span()))
        .boxed();

        // Postfix operators: function call ( ... ) OR dot field access .ident
        let call_args = arg_list.delimited_by(
            just('(').padded_by(ws),
            just(')').padded_by(ws),
        );

        let postfix_op = choice((
            call_args.map(PostfixOp::Call),
            just('.')
                .padded_by(ws)
                .ignore_then(id)
                .map(PostfixOp::Field),
        ));

        // Fold chained calls and field accesses left-to-right: e.g. frame.origin.x or get_pt().x
        let primary = atom
            .foldl(postfix_op.repeated(), |base, op| {
                let span = base.1; // adjust span combination as needed
                match op {
                    PostfixOp::Call(args) => {
                        let call_expr = Expr::Call {
                            callee: Box::new(base),
                            args,
                        };
                        (call_expr, span)
                    }
                    PostfixOp::Field(field) => {
                        let access_expr = Expr::FieldAccess {
                            base: Box::new(base),
                            field,
                        };
                        (access_expr, span)
                    }
                }
            });

        // -------------------------------------------------------------
        // Level 1: Unary Prefix (-x, !flag)
        // -------------------------------------------------------------
        let unary_op = choice((
            just('-').to(UnaryOp::Neg),
            just('!').to(UnaryOp::Not),
        ))
        .map_with(|op, extra| (op, extra.span()))
        .padded_by(ws);
	
        let unary = unary_op
            .repeated()
            .collect::<Vec<_>>()
            .then(primary)
            .map(|(ops, expr)| {
                ops.into_iter().rfold(expr, |operand, (op, _)| {
                    let span = operand.1; // or op_span.union(operand.1)
                    (
                        Expr::Unary {
                            op,
                            expr: Box::new(operand),
                        },
                        span,
                    )
                })
            })
            .boxed();

        // -------------------------------------------------------------
        // Level 2: Multiplicative (*, /, %)
        // -------------------------------------------------------------
        let mult_op = choice((
            just('*').to(BinaryOp::Mul),
            just('/').to(BinaryOp::Div),
            just('%').to(BinaryOp::Mod),
        ));

        let product = unary.clone().foldl(
            mult_op
                .padded_by(ws.clone())
                .then(unary)
                .repeated(),
            |lhs, (op, rhs)| {
                let span = SimpleSpan::from(lhs.1.start..rhs.1.end);
                (
                    Expr::Binary {
                        op,
                        lhs: Box::new(lhs),
                        rhs: Box::new(rhs),
                    },
                    span,
                )
            },
        ).boxed();

        // -------------------------------------------------------------
        // Level 3: Additive (+, -)
        // -------------------------------------------------------------
        let add_op = choice((
            just('+').to(BinaryOp::Add),
            // Reject trailing `->` arrows by ensuring `-` is not followed by `>`
            just('-').then_ignore(just('>').not()).to(BinaryOp::Sub),
        ));

        let sum = product.clone().foldl(
            add_op
                .padded_by(ws.clone())
                .then(product)
                .repeated(),
            |lhs, (op, rhs)| {
                let span = SimpleSpan::from(lhs.1.start..rhs.1.end);
                (
                    Expr::Binary {
                        op,
                        lhs: Box::new(lhs),
                        rhs: Box::new(rhs),
                    },
                    span,
                )
            },
        ).boxed();

        // -------------------------------------------------------------
        // Level 4: Relational (<, <=, >, >=)
        // -------------------------------------------------------------
        let rel_op = choice((
            just("<=").to(BinaryOp::Lte),
            just(">=").to(BinaryOp::Gte),
            just('<').to(BinaryOp::Lt),
            just('>').to(BinaryOp::Gt),
        ));

        let relational = sum.clone().foldl(
            rel_op
                .padded_by(ws.clone())
                .then(sum)
                .repeated(),
            |lhs, (op, rhs)| {
                let span = SimpleSpan::from(lhs.1.start..rhs.1.end);
                (
                    Expr::Binary {
                        op,
                        lhs: Box::new(lhs),
                        rhs: Box::new(rhs),
                    },
                    span,
                )
            },
        ).boxed();

        // -------------------------------------------------------------
        // Level 5: Equality (==, !=)
        // -------------------------------------------------------------
        let eq_op = choice((
            just("==").to(BinaryOp::Eq),
            just("!=").to(BinaryOp::NotEq),
        ));

        let equality = relational.clone().foldl(
            eq_op
                .padded_by(ws.clone())
                .then(relational)
                .repeated(),
            |lhs, (op, rhs)| {
                let span = SimpleSpan::from(lhs.1.start..rhs.1.end);
                (
                    Expr::Binary {
                        op,
                        lhs: Box::new(lhs),
                        rhs: Box::new(rhs),
                    },
                    span,
                )
            },
        ).boxed();

        // -------------------------------------------------------------
        // Level 6: Logical AND (&&)
        // -------------------------------------------------------------
        let logical_and = equality.clone().foldl(
            just("&&")
                .to(BinaryOp::And)
                .padded_by(ws.clone())
                .then(equality)
                .repeated(),
            |lhs, (op, rhs)| {
                let span = SimpleSpan::from(lhs.1.start..rhs.1.end);
                (
                    Expr::Binary {
                        op,
                        lhs: Box::new(lhs),
                        rhs: Box::new(rhs),
                    },
                    span,
                )
            },
        ).boxed();

        // -------------------------------------------------------------
        // Level 7: Logical OR (||)
        // -------------------------------------------------------------
        let logical_or = logical_and.clone().foldl(
            just("||")
                .to(BinaryOp::Or)
                .padded_by(ws.clone())
                .then(logical_and)
                .repeated(),
            |lhs, (op, rhs)| {
                let span = SimpleSpan::from(lhs.1.start..rhs.1.end);
                (
                    Expr::Binary {
                        op,
                        lhs: Box::new(lhs),
                        rhs: Box::new(rhs),
                    },
                    span,
                )
            },
        ).boxed();

        // -------------------------------------------------------------
        // Level 8: Pipeline Operator (|>)
        // -------------------------------------------------------------
        logical_or.clone().foldl(
            just("|>")
                .to(BinaryOp::Pipe)
                .padded_by(ws.clone())
                .then(logical_or)
                .repeated(),
            |lhs, (op, rhs)| {
                let span = SimpleSpan::from(lhs.1.start..rhs.1.end);
                (
                    Expr::Binary {
                        op,
                        lhs: Box::new(lhs),
                        rhs: Box::new(rhs),
                    },
                    span,
                )
            },
        ).boxed()
    });

    let parameter = id
        .padded_by(ws.clone())
        .then_ignore(just(':'))
        .then(ty.clone().map_with(|t, e| (t, e.span())).padded_by(ws.clone()))
        .then(
            just('=')
                .padded_by(ws.clone())
                .ignore_then(expr.clone().padded_by(ws.clone()))
                .or_not(),
        )
        .map(|((name, ty), default)| Parameter { name, ty, default });

    let block = {
        let binding = id
            .padded_by(ws.clone())
            .then_ignore(just('='))
            .then(expr.clone().padded_by(ws.clone()))
            .then_ignore(just(';'))
            .map(|(name, value)| Statement::Binding { name, value });

        let expr_stmt = expr
            .clone()
            .padded_by(ws.clone())
            .then_ignore(just(';'))
            .map(Statement::Expr);

        let stmt = choice((binding, expr_stmt)).boxed();

        stmt.repeated()
            .collect::<Vec<_>>()
            .then(expr.clone().padded_by(ws.clone()))
            .delimited_by(just('{'), just('}'))
            .map(|(statements, result)| Block {
                statements,
                result: Box::new(result),
            })
            .map_with(|b, extra| (b, extra.span()))
            .boxed()
    };

    let fn_decl = text::keyword("fn")
        .ignore_then(id.padded_by(ws))
        .then(
            parameter
                .separated_by(just(','))
                .allow_trailing()
                .collect::<Vec<_>>()
                .delimited_by(just('('), just(')'))
                .padded_by(ws),
        )
        .then_ignore(just("->").padded_by(ws))
        .then(ty.map_with(|t, e| (t, e.span())).padded_by(ws))
        .then(block.padded_by(ws))
        .map(|(((name, parameters), return_type), body)| Function {
            name,
            parameters,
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
