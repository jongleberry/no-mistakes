use super::*;
use crate::codebase::check_facts::{
    collect_check_facts_with_graph_files_playwright_and_sources, CheckFactPlan,
};
use crate::codebase::rules::source_store_for_files;
use crate::codebase::ts_resolver::normalize_path;
use crate::config::v2::{load_v2_config, schema::CatalogConflictAllowance};
use std::path::PathBuf;

fn root() -> PathBuf {
    normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-cases/codebase-analysis/postgres-catalog-supplement/fixture"),
    )
}

#[test]
fn saved_live_payload_prefers_database_conflicts_and_rejects_wrong_scope() {
    let root = root();
    let catalog_path = root.join("catalog.json");
    let sources = source_store_for_files(std::slice::from_ref(&catalog_path));
    let prepared_payload =
        serde_json::from_str(&std::fs::read_to_string(catalog_path).unwrap()).unwrap();
    let file = "01_accounts.sql";
    let facts = no_mistakes_postgres_sql::extract_migration_facts(
        &std::fs::read_to_string(root.join(file)).unwrap(),
    );
    let state = SchemaState::from_named_files(&[(file, &facts)]);
    let scope = Scope {
        migrations: vec![file.into()],
        path: "old.json".into(),
    };
    let input = ProjectInput {
        root: &root,
        sources: &sources,
        schema: Some("public"),
        live_schema: "public",
        live: Some(&prepared_payload),
        treatment: CatalogConflictTreatment::Database,
        severity: CatalogConflicts::Warn,
    };
    let mut reports = Reports::default();
    let projection = project::project(&state, &scope, input, &mut reports)
        .unwrap()
        .unwrap();
    assert!(projection.alternate.is_none());
    let accounts = projection.source.table("accounts").unwrap();
    assert_eq!(accounts.columns[1].name, "dbName");
    assert_eq!(reports.warnings.len(), 2);

    let mismatch = project::project(
        &state,
        &scope,
        ProjectInput {
            live_schema: "audit",
            ..input
        },
        &mut Reports::default(),
    );
    assert!(mismatch.err().unwrap().to_string().contains("incompatible"));
}

#[test]
fn snapshot_only_and_migration_only_scopes_are_distinct_and_cached() {
    let root = root();
    let paths = [root.join("01_accounts.sql"), root.join("catalog.json")];
    let sources = source_store_for_files(&paths);
    let config = load_v2_config(&root, Some(&root.join("saved.yml"))).unwrap();
    let mut plan = CheckFactPlan::default();
    configure_catalog_supplement_plan(&config, &mut plan).unwrap();
    let facts = collect_check_facts_with_graph_files_playwright_and_sources(
        &root,
        paths.to_vec(),
        Vec::new(),
        plan,
        None,
        Arc::clone(&sources),
    );
    let input = ProjectInput {
        root: &root,
        sources: &sources,
        schema: Some("public"),
        live_schema: "public",
        live: None,
        treatment: CatalogConflictTreatment::Sql,
        severity: CatalogConflicts::Warn,
    };
    let mut cache = Projections::default();
    let mut reports = Reports::default();
    let snapshot_scope = Scope {
        migrations: vec![],
        path: "catalog.json".into(),
    };
    let snapshot = cache
        .prepare(snapshot_scope.clone(), input, &facts, &mut reports)
        .unwrap()
        .unwrap();
    assert_eq!(
        cache
            .prepare(snapshot_scope, input, &facts, &mut reports)
            .unwrap()
            .as_deref(),
        Some(snapshot.as_str())
    );
    assert!(cache.primary[&snapshot].table("account_archive").is_some());
    assert!(reports.warnings.is_empty());

    let empty_scope = Scope {
        migrations: vec!["missing/*.sql".into()],
        path: String::new(),
    };
    assert!(cache
        .prepare(empty_scope, input, &facts, &mut reports)
        .unwrap()
        .is_none());

    let migrations = vec!["01_accounts.sql".into()];
    let migration_scope = Scope {
        migrations: migrations.clone(),
        path: String::new(),
    };
    let from_migrations = cache
        .prepare(migration_scope, input, &facts, &mut reports)
        .unwrap()
        .unwrap();
    assert_eq!(
        cache.primary[&from_migrations].coverage(),
        CatalogCoverage::Partial
    );
    let index_rule = RuleDef {
        rule: "postgres-redundant-index".into(),
        ..config.rules[0].clone()
    };
    assert!(!cache.can_bind(&from_migrations, &index_rule));

    let mixed_scope = Scope {
        migrations,
        path: "catalog.json".into(),
    };
    let mixed = cache
        .prepare(mixed_scope, input, &facts, &mut reports)
        .unwrap()
        .unwrap();
    assert_ne!(mixed, from_migrations);
    assert_eq!(reports.warnings.len(), 2);
}

#[test]
fn invalid_and_duplicate_catalog_allowances_are_rejected() {
    let root = root();
    let entries: Vec<Vec<CatalogConflictAllowance>> = serde_json::from_str(
        &std::fs::read_to_string(root.join("invalid-allowances.json")).unwrap(),
    )
    .unwrap();
    for (entries, expected) in entries
        .iter()
        .zip(["non-empty reason", "duplicate postgresCatalog.allow"])
    {
        assert!(Reports::new(entries)
            .err()
            .unwrap()
            .to_string()
            .contains(expected));
    }
}

#[test]
fn ordering_catalog_binds_only_ordering_rules_and_read_errors_do_not_cache() {
    let root = root();
    let sources = source_store_for_files(&[root.join("ordering-catalog.json")]);
    let config = load_v2_config(&root, Some(&root.join("saved.yml"))).unwrap();
    let input = ProjectInput {
        root: &root,
        sources: &sources,
        schema: Some("public"),
        live_schema: "public",
        live: None,
        treatment: CatalogConflictTreatment::Sql,
        severity: CatalogConflicts::Warn,
    };
    let mut cache = Projections::default();
    let mut reports = Reports::default();
    let facts = CheckFactMap::default();
    let missing = Scope {
        migrations: vec![],
        path: "missing-catalog.json".into(),
    };
    assert!(cache
        .prepare(missing.clone(), input, &facts, &mut reports)
        .unwrap_err()
        .to_string()
        .contains("missing-catalog.json"));
    assert!(cache.primary.is_empty());
    let ordering = Scope {
        migrations: vec![],
        path: "ordering-catalog.json".into(),
    };
    let key = cache
        .prepare(ordering, input, &facts, &mut reports)
        .unwrap()
        .unwrap();
    assert_eq!(cache.primary[&key].coverage(), CatalogCoverage::Ordering);
    let column_rule = &config.rules[0];
    let ordering_rule = RuleDef {
        rule: "postgres-conflict-ordering".into(),
        ..column_rule.clone()
    };
    assert!(!cache.can_bind(&key, column_rule));
    assert!(cache.can_bind(&key, &ordering_rule));
    assert!(cache.prepare(missing, input, &facts, &mut reports).is_err());
}

#[test]
fn scope_planning_and_projection_reject_invalid_request_inputs() {
    let root = root();
    let sources = source_store_for_files(&[]);
    let config_for = |name: &str| {
        serde_yaml::from_str::<NoMistakesConfig>(&std::fs::read_to_string(root.join(name)).unwrap())
            .unwrap()
    };
    let invalid_path = config_for("invalid-catalog-path.yml");
    assert!(
        configure_catalog_supplement_plan(&invalid_path, &mut CheckFactPlan::default()).is_err()
    );

    let mut config = config_for("invalid-catalog-option.yml");
    assert!(configure_catalog_supplement_plan(&config, &mut CheckFactPlan::default()).is_err());
    let facts = CheckFactMap::default();
    let prepare = |config: &NoMistakesConfig| {
        catalog_checks(CatalogCheckInputs {
            root: &root,
            config,
            facts: &facts,
            sources: &sources,
            request: CatalogCheckRequest {
                connection_env: None,
                conflicts: None,
                treatment: None,
            },
        })
    };
    assert!(prepare(&config).is_err());
    let invalid: Vec<Vec<CatalogConflictAllowance>> = serde_json::from_str(
        &std::fs::read_to_string(root.join("invalid-allowances.json")).unwrap(),
    )
    .unwrap();
    config.postgres_catalog.allow = invalid.into_iter().next().unwrap();
    assert!(prepare(&config)
        .err()
        .unwrap()
        .to_string()
        .contains("non-empty reason"));
    let mut config = load_v2_config(&root, Some(&root.join("saved.yml"))).unwrap();
    config.rules[0].options["schemaCatalogPath"] = serde_yaml::Value::String(String::new());
    config.postgres_catalog.sql_include = vec!["[".into()];
    assert!(prepare(&config).is_err());
}
