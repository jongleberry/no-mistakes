use super::{scope::migration_scope, *};
use no_mistakes_core::codebase::check_facts::{
    collect_check_facts_with_graph_files_playwright_and_sources, CheckFactPlan,
};
use no_mistakes_core::codebase::rules::source_store_for_files;
use no_mistakes_core::codebase::ts_resolver::normalize_path;
use no_mistakes_core::config::v2::{
    load_v2_config, schema::CatalogConflictAllowance, NoMistakesConfig,
};
use std::path::PathBuf;
use std::sync::Arc;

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
        collect_gaps: false,
    };
    let mut cache = Projections::default();
    let mut reports = Reports::default();
    let snapshot_scope = Scope {
        escaped_roots: vec![],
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
        escaped_roots: vec![],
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
        escaped_roots: vec![],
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
        escaped_roots: vec![],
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

mod live_options;
mod ordering_compatibility;
mod request_errors;
