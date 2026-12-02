use super::{collect_output_labels, Scope};
use sqlparser::ast::Statement;
use sqlparser::dialect::SnowflakeDialect;
use sqlparser::parser::Parser;

#[test]
fn expression_wildcard_keeps_unknown_output_ownership() {
    let sql = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../test-cases/rules/postgres-no-duplicate-keyed-lookups/fixture/view-uses/followups/expression-wildcard.sql"
    ));
    let statements = Parser::parse_sql(&SnowflakeDialect {}, sql).unwrap();
    let [Statement::Query(query)] = statements.as_slice() else {
        panic!("expected one saved SELECT");
    };
    let select = query.body.as_select().unwrap();
    let mut scope = Scope::default();
    collect_output_labels(&mut scope, &select.projection, &[]);
    assert!(scope.wildcard_relations.opaque_peer);
    assert!(scope.output_aliases.is_empty());
}
