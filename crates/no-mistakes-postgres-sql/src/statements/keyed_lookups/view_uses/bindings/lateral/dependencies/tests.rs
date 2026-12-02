use super::super::super::collect_bindings;
use super::LateralDependencies;
use crate::fx::FxHashSet;
use sqlparser::ast::Statement;
use sqlparser::dialect::PostgreSqlDialect;
use sqlparser::parser::Parser;

#[test]
fn joined_outputs_keep_filters_from_alias_free_lateral_inputs() {
    let sql = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../test-cases/rules/postgres-no-duplicate-keyed-lookups/fixture/view-uses/followups/alias-free-lateral.sql"
    ));
    let statements = Parser::parse_sql(&PostgreSqlDialect {}, sql).unwrap();
    let proofs: Vec<_> = statements
        .iter()
        .map(|statement| {
            let Statement::Query(query) = statement else {
                panic!("expected a saved SELECT");
            };
            let mut candidates = Vec::new();
            let scope = collect_bindings(
                query.body.as_select().unwrap(),
                false,
                |_| false,
                &[],
                &mut candidates,
                &mut FxHashSet::default(),
            );
            assert_eq!(candidates[0].relation, "view_people");
            LateralDependencies::independence(&scope.lateral_outputs["j"], "id", 0)
        })
        .collect();
    assert_eq!(proofs, [None, Some(Vec::new())]);
}

#[test]
fn catalog_only_merge_keeps_other_join_input_candidates() {
    let sql = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../test-cases/rules/postgres-no-duplicate-keyed-lookups/fixture/view-uses/followups/catalog-only-joined-columns.sql"
    ));
    let statements = Parser::parse_sql(&PostgreSqlDialect {}, sql).unwrap();
    let [Statement::Query(query)] = statements.as_slice() else {
        panic!("expected one saved SELECT");
    };
    let mut candidates = Vec::new();
    let scope = collect_bindings(
        query.body.as_select().unwrap(),
        true,
        |_| false,
        &[],
        &mut candidates,
        &mut FxHashSet::default(),
    );
    let output = &scope.join_outputs["j"];
    assert!(super::super::super::catalog_only(
        &output.merged_using["id"]
    ));
    assert!(output
        .column_candidates(Some("id"))
        .any(|index| candidates[index].relation == "view_ids"));
}
