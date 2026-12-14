use super::{has_unknown_relation, judge_statement, verdict_checks};
use crate::bounded_statements::options::{compile_options, RuleOptions};
use crate::bounded_statements::view_bounds::ViewBounds;
use no_mistakes_postgres_engine::{
    extract_sql_statement_facts, SchemaCatalog, SqlBoundItem, SqlBoundItemKind, SqlBoundQuery,
    SqlVerdictStatus,
};
use no_mistakes_postgres_sql::statements::project_bounds;

#[test]
fn values_and_opaque_items_are_not_unknown_relations() {
    let query = SqlBoundQuery {
        items: vec![
            SqlBoundItem::new(SqlBoundItemKind::Other, None, (1, 1)),
            SqlBoundItem::new(SqlBoundItemKind::Opaque, None, (1, 8)),
        ],
        ..Default::default()
    };
    assert!(!has_unknown_relation(
        &query,
        &SchemaCatalog::default(),
        &ViewBounds::default(),
    ));
}

#[test]
fn builtin_catalog_relation_is_known_for_bounded_select() {
    let sql = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../test-cases/rules/postgres-bounded-statements/fixture/catalog-resolution/sql/builtin-verdict.sql"
    ));
    let statement = extract_sql_statement_facts(sql);
    let catalog = SchemaCatalog::default();
    let views = ViewBounds::default();
    let bounds = project_bounds(&statement, &catalog);
    assert_eq!(bounds.len(), 1);
    assert!(!has_unknown_relation(&bounds[0].query, &catalog, &views));
}

#[test]
fn verdict_checks_and_judge_statement_report_clear_violation_and_abstain() {
    let opts = compile_options(&RuleOptions::default()).unwrap();
    assert_eq!(verdict_checks(&opts), vec!["select", "update", "delete"]);

    let catalog = SchemaCatalog::from_json(include_str!(
        "../../../../../test-cases/rules/postgres-bounded-statements/fixture/schema.json"
    ))
    .unwrap();
    let views = ViewBounds::default();

    let unbounded = extract_sql_statement_facts("SELECT id FROM orders;");
    assert_eq!(
        judge_statement("select", &unbounded, &opts, &catalog, &views).status,
        SqlVerdictStatus::Violation
    );

    let bounded = extract_sql_statement_facts("SELECT id FROM orders LIMIT 5;");
    assert_eq!(
        judge_statement("select", &bounded, &opts, &catalog, &views).status,
        SqlVerdictStatus::ProvenClear
    );

    let unknown = extract_sql_statement_facts("SELECT id FROM unknown_table;");
    assert_eq!(
        judge_statement("select", &unknown, &opts, &catalog, &views).status,
        SqlVerdictStatus::Abstain
    );
}
