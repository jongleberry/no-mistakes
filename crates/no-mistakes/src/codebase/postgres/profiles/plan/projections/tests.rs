use crate::codebase::check_facts::CheckFactPlan;

fn plan(name: &str) -> CheckFactPlan {
    let root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/postgres-facts/grouping/fixture");
    let source = std::fs::read_to_string(root.join(format!("{name}.yml"))).unwrap();
    let config = serde_yaml::from_str(&source).unwrap();
    let mut plan = CheckFactPlan::default();
    crate::codebase::postgres::profiles::configure_prepared_postgres_plan(
        &root, &config, &mut plan,
    )
    .unwrap();
    plan
}

#[test]
fn grouping_projection_requires_an_enabled_catalog_backed_rule() {
    for name in ["no-catalog", "empty-catalog", "disabled"] {
        let actual = plan(name);
        assert!(!actual.postgres_grouping, "{name}");
        assert!(!actual.wants_full_sql_locations(), "{name}");
    }
    let actual = plan("catalog");
    assert!(actual.postgres_grouping);
    assert!(actual.postgres_dml);
    assert!(actual.wants_full_sql_locations());
}

#[test]
fn grouping_demand_survives_plan_merging_in_both_directions() {
    let mut merged = CheckFactPlan::default();
    merged.include(plan("catalog"));
    assert!(merged.postgres_grouping);
    assert!(merged.wants_full_sql_locations());
    merged.include(plan("no-catalog"));
    assert!(merged.postgres_grouping);
    assert!(merged.wants_full_sql_locations());
}

#[test]
fn catalog_count_embedded_complexity_does_not_request_full_dml() {
    let config: crate::config::v2::NoMistakesConfig = serde_yaml::from_str(
        r#"
rules:
  - rule: postgres-catalog-counts
    scope: repository
    options:
      schemaCatalogPath: schema.json
      baselineFile: counts.json
      importSpecifier: "@example/db"
      shapes:
        - {name: materialized, select: {kind: sql-shape, shape: materialized}}
"#,
    )
    .unwrap();
    let mut plan = CheckFactPlan::default();
    crate::codebase::postgres::profiles::configure_prepared_postgres_plan(
        std::path::Path::new("."),
        &config,
        &mut plan,
    )
    .unwrap();
    assert!(plan.postgres_embedded_query_complexity);
    assert!(!plan.postgres_dml);
    assert!(!plan.postgres_variants);
}

#[test]
fn catalog_count_embedded_complexity_requires_executor_selection() {
    let config: crate::config::v2::NoMistakesConfig = serde_yaml::from_str(
        r#"
rules:
  - rule: postgres-catalog-counts
    scope: repository
    options:
      schemaCatalogPath: schema.json
      baselineFile: counts.json
      sqlInclude: ["queries/**/*.sql"]
      shapes:
        - {name: materialized, select: {kind: sql-shape, shape: materialized}}
"#,
    )
    .unwrap();
    let mut plan = CheckFactPlan::default();
    crate::codebase::postgres::profiles::configure_prepared_postgres_plan(
        std::path::Path::new("."),
        &config,
        &mut plan,
    )
    .unwrap();
    assert!(plan.postgres_query_complexity);
    assert!(!plan.postgres_embedded_query_complexity);
}
