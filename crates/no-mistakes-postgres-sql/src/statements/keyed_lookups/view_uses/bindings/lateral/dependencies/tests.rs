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
