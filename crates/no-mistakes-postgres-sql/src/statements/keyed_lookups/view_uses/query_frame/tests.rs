use super::{collect_output_labels, Scope};
use sqlparser::ast::Statement;
use sqlparser::dialect::{PostgreSqlDialect, SnowflakeDialect};
use sqlparser::parser::Parser;

#[test]
fn lateral_cte_columns_resolve_locally_and_preserve_correlated_definitions() {
    let sql = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../test-cases/rules/postgres-no-duplicate-keyed-lookups/fixture/view-uses/followups/lateral-cte-column-owners.sql"
    ));
    let statements = Parser::parse_sql(&PostgreSqlDialect {}, sql).unwrap();
    let mut views = Vec::new();
    for statement in &statements {
        super::super::facts::collect(statement, &mut views);
    }
    let keys: Vec<_> = views.iter().map(|view| view.proven_id).collect();
    assert_eq!(keys, [true, true, true, false]);
}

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
    collect_output_labels(&mut scope, select, &[], None);
    assert!(scope.wildcard_relations.opaque_peer);
    assert!(scope.output_aliases.is_empty());
}

#[test]
fn visible_ctes_resolve_plain_view_sort_and_distinct_labels() {
    let sql = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../test-cases/rules/postgres-no-duplicate-keyed-lookups/fixture/view-uses/followups/cte-view-sort-labels.sql"
    ));
    let statements = Parser::parse_sql(&PostgreSqlDialect {}, sql).unwrap();
    let mut views = Vec::new();
    for statement in &statements {
        super::super::facts::collect(statement, &mut views);
    }
    let embeddings: Vec<_> = views.iter().map(|view| view.whole_row_on_id).collect();
    assert_eq!(embeddings, [true, true, true, false]);
}
