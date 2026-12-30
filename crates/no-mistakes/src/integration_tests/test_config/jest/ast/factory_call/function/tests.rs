use super::super::export::Callee;
use super::extract_callable;
use oxc_ast::ast::{Expression, Statement};
use std::path::Path;

fn parse_fn(src: &str) -> Option<(Vec<String>, bool)> {
    crate::integration_tests::runner_config::with_program(
        Path::new("factory.cjs"),
        src,
        |program, _| {
            let Statement::ExpressionStatement(stmt) = program.body.first()? else {
                return None;
            };
            let callee = match &stmt.expression {
                Expression::ParenthesizedExpression(p) => match &p.expression {
                    Expression::ArrowFunctionExpression(a) => Callee::Arrow(a),
                    Expression::FunctionExpression(f) => Callee::Function(f),
                    _ => return None,
                },
                _ => return None,
            };
            extract_callable(callee).map(|(params, _)| {
                (
                    params.into_iter().map(|p| p.name.to_string()).collect(),
                    true,
                )
            })
        },
    )
    .ok()
    .flatten()
}

#[test]
fn recognizes_simple_single_return_functions() {
    assert_eq!(parse_fn("(() => ({ a: 1 }))"), Some((vec![], true)));
    assert_eq!(
        parse_fn("(() => { return { a: 1 }; })"),
        Some((vec![], true))
    );
    assert_eq!(
        parse_fn("(function(opts) { return opts; })"),
        Some((vec!["opts".into()], true))
    );
    assert_eq!(
        parse_fn("(function(a, b = {}) { return a; })"),
        Some((vec!["a".into(), "b".into()], true))
    );
    assert_eq!(parse_fn("(({ a }) => a)"), None);
    assert_eq!(
        parse_fn("(function(opts) { const x = 1; return opts; })"),
        None
    );
}
