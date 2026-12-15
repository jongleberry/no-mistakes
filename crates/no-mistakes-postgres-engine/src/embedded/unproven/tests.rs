use super::member_query_text;
use oxc_ast::ast::{Expression, Statement};
use std::path::Path;

#[test]
fn member_query_text_uses_the_last_proven_value() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/postgres-facts/embedded/query-object.ts");
    let source = std::fs::read_to_string(&path).unwrap();
    no_mistakes_ts_facts::ast::with_program(&path, &source, |program, _| {
        let texts: Vec<_> = program
            .body
            .iter()
            .map(|stmt| {
                let Statement::ExpressionStatement(stmt) = stmt else {
                    panic!("expected expression statement");
                };
                let Expression::CallExpression(call) = &stmt.expression else {
                    panic!("expected call expression");
                };
                member_query_text(call).map(|value| {
                    let Expression::StringLiteral(text) = value else {
                        panic!("expected a literal");
                    };
                    no_mistakes_ts_facts::ast::js_literal(text).into_owned()
                })
            })
            .collect();
        assert_eq!(
            texts,
            [
                None,
                Some("SELECT 1".into()),
                None,
                None,
                Some("SELECT 2".into()),
                Some("SELECT 1".into()),
                Some("SELECT 3".into()),
                None,
                None
            ]
        );
    })
    .unwrap();
}
