use no_mistakes::codebase::check_facts::{
    collect_check_facts_with_graph_files_playwright_and_sources, CheckFactPlan,
};
use no_mistakes::codebase::postgres::{
    catalog_checks, configure_catalog_supplement_plan, extract_executed_postgres_sql_with_imports,
    CatalogCheckInputs, CatalogCheckRequest, EmbeddedSqlOptions, ExecutedPostgresSource,
};
use no_mistakes::codebase::rules::source_store_for_files;
use no_mistakes::codebase::ts_resolver::normalize_path;
use no_mistakes::config::v2::load_v2_config;
use std::path::PathBuf;
use std::sync::Arc;

#[test]
fn executed_sql_projects_engine_facts_into_source_results() {
    let source = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../fixtures/postgres-facts/embedded/closed-identifiers-exported-flat.ts"
    ));
    let results = extract_executed_postgres_sql_with_imports(
        &[ExecutedPostgresSource {
            file_name: "closed-identifiers-exported-flat.ts".into(),
            source: source.into(),
        }],
        &EmbeddedSqlOptions::configured("@example/db", &[]),
        &[],
    )
    .unwrap();

    assert_eq!(results.len(), 3);
    for (sql, relation) in results.iter().zip(["app.users", "app.posts"]) {
        assert!(sql.complete, "{sql:#?}");
        assert!(
            sql.sql_text.as_deref().unwrap().contains(relation),
            "{sql:#?}"
        );
    }
    assert!(!results[2].complete, "{:#?}", results[2]);
}

#[test]
fn catalog_checks_projects_ordering_catalog_with_migrations() {
    let root = normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-cases/codebase-analysis/postgres-catalog-supplement/fixture"),
    );
    let paths = [
        root.join("01_accounts.sql"),
        root.join("partial-evidence.ts"),
        root.join("ordering-with-migrations.json"),
    ];
    let sources = source_store_for_files(&paths);
    let config = load_v2_config(&root, Some(&root.join("ordering-with-migrations.yml"))).unwrap();
    let mut plan = CheckFactPlan::default();
    configure_catalog_supplement_plan(&config, &mut plan, false).unwrap();
    let facts = collect_check_facts_with_graph_files_playwright_and_sources(
        &root,
        paths.to_vec(),
        Vec::new(),
        plan,
        None,
        Arc::clone(&sources),
    );
    let result = catalog_checks(CatalogCheckInputs {
        root: &root,
        config: &config,
        facts: &facts,
        files: &paths,
        sources: &sources,
        request: CatalogCheckRequest {
            connection_env: None,
            conflicts: None,
            treatment: None,
        },
    })
    .unwrap()
    .unwrap();

    assert!(result.errors.is_empty(), "{:#?}", result.errors);
    assert!(result.alternate.is_none());
    assert!(result.config.rules.iter().all(|rule| rule.enabled));
    let alias = result.config.rules[0].options["schemaCatalogPath"]
        .as_str()
        .unwrap();
    assert!(
        alias.starts_with(".no-mistakes/catalog-projections/"),
        "{alias}"
    );
    assert_eq!(
        result.config.rules[1].options["schemaCatalogPath"].as_str(),
        Some(alias)
    );
    assert_eq!(
        result.config.rules[2].options["schemaCatalogPath"].as_str(),
        Some(alias)
    );
}
