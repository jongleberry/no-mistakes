use super::{blocks_guard, skip_targets};
use sqlparser::ast::{Expr, SetExpr, Statement};
use sqlparser::dialect::PostgreSqlDialect;
use sqlparser::parser::Parser;

#[test]
fn table_query_ast_keeps_its_wait_policy() {
    let statements = Parser::parse_sql(
        &PostgreSqlDialect {},
        include_str!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../fixtures/postgres-facts/statements/lock-guard-table-ast.sql"
        )),
    )
    .unwrap();
    let expected = [true, false, true];
    assert_eq!(statements.len(), expected.len());
    for (statement, expected) in statements.iter().zip(expected) {
        let Statement::Delete(delete) = statement else {
            panic!("expected DELETE, got {statement}");
        };
        let Some(Expr::Exists { subquery, .. }) = &delete.selection else {
            panic!("expected EXISTS in {statement}");
        };
        assert!(matches!(subquery.body.as_ref(), SetExpr::Table(_)));
        assert_eq!(
            blocks_guard(subquery, false, &skip_targets(subquery), &|_| false),
            expected,
            "{statement}"
        );
    }
}
