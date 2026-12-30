use super::{
    extract_create_table_metadata, extract_dml_write_targets, extract_locking_select_metadata,
    extract_migration_facts,
};
use crate::codebase::check_facts::CheckFactPlan;

#[test]
fn check_fact_plan_include_merges_postgres_flags() {
    let mut plan = CheckFactPlan::default();
    assert!(!plan.postgres_schema);
    assert!(!plan.embedded_sql);
    plan.include(CheckFactPlan {
        postgres_schema: true,
        ..CheckFactPlan::default()
    });
    assert!(plan.postgres_schema);
    assert!(!plan.embedded_sql);
    plan.include(CheckFactPlan {
        embedded_sql: true,
        ..CheckFactPlan::default()
    });
    assert!(plan.postgres_schema);
    assert!(plan.embedded_sql);
    assert!(!plan.postgres_dml);
    plan.include(CheckFactPlan {
        postgres_dml: true,
        ..CheckFactPlan::default()
    });
    plan.include(CheckFactPlan::default());
    assert!(plan.postgres_schema);
    assert!(plan.embedded_sql);
    assert!(plan.postgres_dml);
}

#[test]
fn public_extractors_are_callable_from_the_module_root() {
    let tables = extract_create_table_metadata("CREATE TABLE t (id int);");
    assert_eq!(tables[0].table_name, "t");
    let schema = extract_migration_facts("CREATE TABLE t (id int PRIMARY KEY);");
    assert_eq!(schema.indexes[0].leading_column.as_deref(), Some("id"));
    assert_eq!(
        extract_dml_write_targets("UPDATE items SET note = 1"),
        ["items"]
    );
    let locks =
        extract_locking_select_metadata("SELECT * FROM t WHERE id = ANY($1) FOR UPDATE").unwrap();
    assert!(locks[0].has_multi_row_predicate);
}

/// Existing behavior fixtures select their database explicitly; omission tests
/// deliberately construct rule options without this helper.
pub(crate) fn fixture_rule_options(yaml: &str) -> crate::config::v2::schema::RuleOptions {
    let mut options: crate::config::v2::schema::RuleOptions = serde_yaml::from_str(yaml).unwrap();
    if !options.contains_key("importSpecifier") {
        options.set("importSpecifier", "@example/db").unwrap();
    }
    options
}
