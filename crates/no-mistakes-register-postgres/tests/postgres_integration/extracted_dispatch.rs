use no_mistakes_core::codebase::check_facts::{
    collect_check_facts_with_graph_files_playwright_and_sources, CheckFactPlan,
};
use no_mistakes_core::codebase::rules::filesystem_dispatch::call_site_facts::prepare_call_site_facts;
use no_mistakes_core::codebase::ts_source::{FileInventory, SourceStore, VisiblePathSnapshot};
use no_mistakes_core::config::v2::{
    discover::parse_v2_config_quiet,
    schema::{NoMistakesConfig, RuleDef, RuleScope},
};
use no_mistakes_register_postgres::postgres::{
    configure_prepared_postgres_plan, configured_embedded_sql_options, EmbeddedSqlOptions,
    SqlObligationVerdict, SqlRuleApplication, SqlVerdictStatus,
};
use no_mistakes_register_postgres::CheckFactMapPostgresExt as _;
use std::path::{Path, PathBuf};
use std::sync::Arc;

fn advisory_row() -> SqlObligationVerdict {
    SqlObligationVerdict {
        profile: EmbeddedSqlOptions::default(),
        rule: "policy".into(),
        application: None,
        subcheck: "first".into(),
        file: "missing.ts".into(),
        span: (0, 1),
        status: SqlVerdictStatus::Abstain,
        advisory: true,
        evidence: None,
        known_prefix: None,
        helper_lines: Vec::new(),
        residual_reasons: vec!["opaque".into()],
    }
}

#[test]
fn low_display_locations_require_the_exact_rule_local_application() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/postgres-no-offset/fixture/opaque-escape-sites");
    let root = no_mistakes_core::codebase::ts_resolver::normalize_path(&root);
    let path = root.join("src/mixed.mts");
    let mut config = no_mistakes_core::config::v2::load_v2_config(
        &root,
        Some(&root.join(".no-mistakes-mixed.yml")),
    )
    .unwrap();
    let sources = Arc::new(SourceStore::new(Arc::new(FileInventory::from_paths(
        std::slice::from_ref(&path),
    ))));
    no_mistakes_core::codebase::rules::analysis_policy::prepare_rule_analysis(
        &root,
        &mut config,
        std::slice::from_ref(&path),
        &sources,
    )
    .unwrap();
    let applications = config.rule_applications("postgres-no-offset");
    for (application, effort) in applications.iter().zip([
        no_mistakes_core::config::v2::Effort::Low,
        no_mistakes_core::config::v2::Effort::Max,
    ]) {
        assert_eq!(
            config.effective_rule_analysis(application).unwrap().effort,
            effort
        );
    }
    let mut plan = CheckFactPlan::default();
    configure_prepared_postgres_plan(&root, &config, &mut plan).unwrap();
    let facts = collect_check_facts_with_graph_files_playwright_and_sources(
        &root,
        vec![path.clone()],
        Vec::new(),
        plan,
        None,
        sources.clone(),
    );
    let source = sources.read_path(&path).unwrap();
    let start = source.find("read, // MAX_SITE").unwrap() as u32;
    let mut low = advisory_row();
    low.rule = "postgres-no-offset".into();
    low.profile = EmbeddedSqlOptions::configured("@example/db", &[]);
    low.file = "src/mixed.mts".into();
    low.span = (start, start + 4);
    low.application = Some(SqlRuleApplication {
        index: 0,
        name: Some("low-helper".into()),
    });
    let mut max = low.clone();
    max.application = Some(SqlRuleApplication {
        index: 1,
        name: Some("max-helper".into()),
    });
    assert_eq!(facts.prepared_low_sql_display_line(&root, &low), Some(3));
    let mut backslash_low = low.clone();
    backslash_low.file = r"src\mixed.mts".into();
    assert_eq!(
        facts.prepared_low_sql_display_line(&root, &backslash_low),
        Some(3)
    );
    assert_eq!(facts.prepared_low_sql_display_line(&root, &max), None);
    let mut wrong = low.clone();
    wrong.rule = "postgres-no-unbounded-sql-identifier".into();
    assert_eq!(facts.prepared_low_sql_display_line(&root, &wrong), None);
    wrong = low.clone();
    wrong.span = (0, 1);
    assert_eq!(facts.prepared_low_sql_display_line(&root, &wrong), None);
    wrong = low.clone();
    wrong.file = "missing.mts".into();
    assert_eq!(facts.prepared_low_sql_display_line(&root, &wrong), None);
    let mut advice = Vec::new();
    no_mistakes_core::check_runner::results::advisories::sql::merge_sql(
        &mut advice,
        &root,
        &sources,
        &facts,
        &config,
        &[low.clone(), max.clone()],
        None,
    );
    assert_eq!(advice.len(), 2);
    let low_advice = advice
        .iter()
        .find(|row| row.message.contains("application \"low-helper\" (#1): "))
        .unwrap();
    let max_advice = advice
        .iter()
        .find(|row| row.message.contains("application \"max-helper\" (#2): "))
        .unwrap();
    assert_eq!(low_advice.line, 3);
    assert_eq!(max_advice.line, 4);
    assert_eq!(
        low.span, max.span,
        "display projection must never rewrite verdict identity"
    );
}

#[test]
fn schema_catalog_rules_prepare_a_catalog_without_call_sites() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/postgres/column-requires-trigger");
    let mut config = NoMistakesConfig::default();
    config.rules.push(RuleDef {
        rule: "postgres-column-requires-trigger".to_string(),
        scope: Some(RuleScope::Repository),
        options: serde_yaml::from_str("schemaCatalogPath: schema.json\n").unwrap(),
        ..RuleDef::default()
    });
    let snapshot = VisiblePathSnapshot::from_paths(&root, &[root.join("schema.json")]);
    let sources = snapshot.source_store_for(&root);
    let facts = prepare_call_site_facts(
        &root,
        &config,
        &sources.inventory().target_file_paths(),
        &sources,
        None,
    )
    .unwrap()
    .expect("catalog demand");
    assert!(facts.postgres_schema_catalog("schema.json").is_ok());
}

#[test]
fn standalone_schema_and_catalog_rules_share_complete_fact_demand() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/postgres/identifier-length/standalone-prepared");
    let config =
        no_mistakes_core::config::v2::load_v2_config(&root, Some(&root.join(".no-mistakes.yml")))
            .unwrap();
    let files = vec![root.join("schema.sql"), root.join("schema.json")];
    let snapshot = VisiblePathSnapshot::from_paths(&root, &files);
    let sources = snapshot.source_store_for(&root);
    let facts = prepare_call_site_facts(
        &root,
        &config,
        &sources.inventory().target_file_paths(),
        &sources,
        None,
    )
    .unwrap()
    .unwrap();
    assert!(facts.postgres_schema_catalog("schema.json").is_ok());
    assert!(facts.postgres_schema_file(&files[0]).is_ok());
    assert_eq!(sources.physical_read_count(), 2);
}

#[test]
fn standalone_explain_write_rule_prepares_only_selected_sql() {
    let root = no_mistakes_core::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-cases/rules/postgres-explain-write-rollback/fixture/cases"),
    );
    let config =
        no_mistakes_core::config::v2::load_v2_config(&root, Some(&root.join(".no-mistakes.yml")))
            .unwrap();
    let selected = root.join("benchmarks/transactions.sql");
    let outside = root.join("other/outside.sql");
    let files = [selected.clone(), outside.clone()];
    let snapshot = VisiblePathSnapshot::from_paths(&root, &files);
    let sources = snapshot.source_store_for(&root);
    let facts = prepare_call_site_facts(&root, &config, &files, &sources, None)
        .unwrap()
        .unwrap();
    assert_eq!(
        facts
            .postgres()
            .explain_write_rollback(&selected)
            .unwrap()
            .writes
            .len(),
        11
    );
    assert!(facts.postgres().explain_write_rollback(&outside).is_err());
    assert_eq!(sources.physical_read_count(), 1);
}

fn strings(config: &NoMistakesConfig, index: usize, key: &str) -> Vec<String> {
    config.rules[index].options[key]
        .as_sequence()
        .unwrap_or_else(|| panic!("{key} should be a list"))
        .map(|value| value.as_str().unwrap().to_string())
        .collect()
}

#[test]
fn shared_project_injects_equal_executor_options_and_one_profile() {
    const SHARED: &str = r#"
projects:
  db:
    root: backend
    include: ["services/**"]
    postgres:
      sqlInclude: ["migrations/**"]
      schemaCatalogPath: data-stores/psql/schema-snapshot/catalog.json
      unanalyzableSql: ignore
      executors:
        importSpecifier: "@example/db"
        factoryNames: [beginTransaction]
        typeNames: [TransactionQuery]
        trustedSqlTags: [{ module: "@example/db", name: sql }]
rules:
  - rule: postgres-no-offset
    projects: [db]
  - rule: postgres-require-query-annotation
    projects: [db]
"#;
    let config =
        parse_v2_config_quiet(Path::new("."), SHARED, Path::new(".no-mistakes.yml")).unwrap();
    assert!(config.postgres_project_scope_materialized);
    for rule in &config.rules {
        assert_eq!(rule.options["importSpecifier"], "@example/db");
        assert_eq!(
            strings(&config, 0, "executorFactoryNames"),
            strings(&config, 1, "executorFactoryNames")
        );
        assert_eq!(
            rule.options["schemaCatalogPath"],
            "backend/data-stores/psql/schema-snapshot/catalog.json"
        );
        assert_eq!(rule.options["sqlIncludeLocked"], true);
        assert!(rule.options.get("executorNames").is_none());
    }
    assert_eq!(
        strings(&config, 0, "sqlInclude"),
        ["backend/migrations/**".to_string()]
    );
    let profiles = configured_embedded_sql_options(
        &config,
        &["postgres-no-offset", "postgres-require-query-annotation"],
    )
    .unwrap();
    assert_eq!(profiles.len(), 1);
    assert_eq!(profiles[0].import_specifier, "@example/db");
    assert_eq!(
        profiles[0].executor_names,
        ["query".to_string(), "read".to_string(), "write".to_string()]
    );
    assert_eq!(profiles[0].executor_factory_names, ["beginTransaction"]);
    assert_eq!(profiles[0].executor_type_names, ["TransactionQuery"]);
    assert!(profiles[0]
        .executor_factory_names
        .iter()
        .all(|name| name != "query"));
}
