use super::{extract_fetch_method, FetchMethodEnv};
use std::path::Path;

#[test]
fn empty_env_extracts_default_get() {
    no_mistakes_ts_facts::ast::with_program(
        Path::new("fixture.ts"),
        "fetch('/api/health');",
        |program, _| {
            let oxc_ast::ast::Statement::ExpressionStatement(stmt) = &program.body[0] else {
                panic!("expected expression statement");
            };
            let oxc_ast::ast::Expression::CallExpression(call) = &stmt.expression else {
                panic!("expected call expression");
            };
            assert_eq!(
                extract_fetch_method(&call.arguments, &FetchMethodEnv::empty()).as_deref(),
                Some("GET")
            );
        },
    )
    .unwrap();
}
