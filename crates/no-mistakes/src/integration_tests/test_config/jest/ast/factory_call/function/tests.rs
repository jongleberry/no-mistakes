use super::single_expr_function;
use oxc_ast::ast::Statement;
use std::path::Path;

fn parse_fn(src: &str) -> Option<(Option<String>, bool)> {
    crate::integration_tests::runner_config::with_program(
        Path::new("factory.cjs"),
        src,
        |program, _| {
            let Statement::ExpressionStatement(stmt) = program.body.first()? else {
                return None;
            };
            single_expr_function(&stmt.expression).map(|(p, _)| (p, true))
        },
    )
    .ok()
    .flatten()
}

#[test]
fn recognizes_zero_and_one_param_single_return_functions() {
    assert_eq!(parse_fn("(() => ({ a: 1 }))"), Some((None, true)));
    assert_eq!(parse_fn("(() => { return { a: 1 }; })"), Some((None, true)));
    assert_eq!(
        parse_fn("(function(opts) { return opts; })"),
        Some((Some("opts".into()), true))
    );
    assert_eq!(parse_fn("(({ a }) => a)"), None);
    assert_eq!(
        parse_fn("(function(opts) { const x = 1; return opts; })"),
        None
    );
}
