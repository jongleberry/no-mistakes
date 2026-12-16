use super::super::tests::parse;

#[test]
fn catalog_counts_inherits_executor_scope_for_sql_shapes() {
    let config = parse(
        r#"
projects:
  db:
    postgres:
      sqlInclude: ["migrations/**"]
      schemaCatalogPath: catalog.json
      executors:
        importSpecifier: "@example/db"
        factoryNames: [beginTransaction]
        typeNames: [TransactionQuery]
      unanalyzableSql: report
rules:
  - rule: postgres-catalog-counts
    projects: [db]
    options:
      baselineFile: counts.json
      shapes:
        - {name: materialized, select: {kind: sql-shape, shape: materialized}}
"#,
    )
    .unwrap();
    let options = &config.rules[0].options;
    assert_eq!(options["importSpecifier"], "@example/db");
    assert_eq!(options["executorFactoryNames"][0], "beginTransaction");
    assert_eq!(options["executorTypeNames"][0], "TransactionQuery");
    assert_eq!(options["schemaCatalogPath"], "catalog.json");
    assert_eq!(options["sqlInclude"][0], "migrations/**");
    assert_eq!(options["sqlIncludeLocked"], true);
    assert_eq!(options["unanalyzableSql"], "fail");
}

#[test]
fn catalog_counts_catalog_only_project_does_not_require_executors() {
    let config = parse(
        r#"
projects:
  db:
    postgres:
      schemaCatalogPath: catalog.json
rules:
  - rule: postgres-catalog-counts
    projects: [db]
    options:
      baselineFile: counts.json
      shapes:
        - {name: tables, select: {kind: tables}}
"#,
    )
    .unwrap();
    let options = &config.rules[0].options;
    assert_eq!(options["schemaCatalogPath"], "catalog.json");
    assert!(options.get("importSpecifier").is_none());
    assert_eq!(options["sqlIncludeLocked"], true);
}
