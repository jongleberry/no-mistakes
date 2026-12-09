use super::{scope::migration_scope, *};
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

fn fixture(name: &str) -> PathBuf {
    root().join(name)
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
        shape: false,
        migrations: vec![file.into()],
        path: "old.json".into(),
    };
    let input = ProjectInput {
        root: &root,
        sources: &sources,
        schema: Some("public"),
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
            schema: Some("audit"),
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
    configure_catalog_supplement_plan(&config, &mut plan, false).unwrap();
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
        live: None,
        treatment: CatalogConflictTreatment::Sql,
        severity: CatalogConflicts::Warn,
    };
    let mut cache = Projections::default();
    let mut reports = Reports::default();
    let snapshot_scope = Scope {
        shape: false,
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
        shape: false,
        migrations: vec!["missing/*.sql".into()],
        path: String::new(),
    };
    assert!(cache
        .prepare(empty_scope, input, &facts, &mut reports)
        .unwrap()
        .is_none());

    let migrations = vec!["01_accounts.sql".into()];
    let migration_scope = Scope {
        shape: false,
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
        shape: false,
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

mod ordering_compatibility;
mod request_errors;

#[test]
fn the_default_live_observation_keeps_replay_facts_from_other_schemas() {
    let root =
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/postgres/schema-supplement");
    let catalog = root.join("review-scope.json");
    let sources = source_store_for_files(std::slice::from_ref(&catalog));
    let observed = serde_json::from_reader(std::fs::File::open(catalog).unwrap()).unwrap();
    let file = "review-scope.sql";
    let facts = no_mistakes_postgres_sql::extract_migration_facts(
        &std::fs::read_to_string(root.join(file)).unwrap(),
    );
    let state = SchemaState::from_named_files(&[(file, &facts)]);
    let input = ProjectInput {
        root: &root,
        sources: &sources,
        schema: None,
        live: Some(&observed),
        treatment: CatalogConflictTreatment::Skip,
        severity: CatalogConflicts::Warn,
    };
    let scope = Scope {
        shape: false,
        migrations: vec![file.into()],
        path: String::new(),
    };
    let result = project::project(&state, &scope, input, &mut Reports::default())
        .unwrap()
        .unwrap();
    assert!(result.source.relation("public.entries").is_some());
    assert!(result.source.relation("audit.entries").is_some());
}

mod live_options;
