use super::*;
use no_mistakes_core::codebase::check_facts::CheckFactMap;
use no_mistakes_core::config::v2::{
    schema::{RuleDef, RuleScope},
    NoMistakesConfig,
};
use std::path::PathBuf;
use std::sync::Arc;

fn fixture(name: &str) -> PathBuf {
    no_mistakes_core::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-cases/rules/postgres-explicit-columns/fixture")
            .join(name),
    )
}

fn config_yaml(yaml: &str) -> NoMistakesConfig {
    NoMistakesConfig {
        rules: vec![RuleDef {
            rule: RULE_ID.to_string(),
            scope: Some(RuleScope::Repository),
            options: crate::tests::fixture_rule_options(yaml),
            ..Default::default()
        }],
        ..Default::default()
    }
}

#[test]
fn prepared_catalog_errors_when_the_fact_entry_is_broken_or_missing() {
    let root = fixture("edges");
    let sql = root.join("sql/qualified.sql");
    let sources = super::super::source_store_for_files(&[root.join("schema.json"), sql.clone()]);
    let mut broken = CheckFactMap::default();
    broken.postgres_catalogs_mut().insert(
        "missing/schema.json".to_string(),
        Err(Arc::new(anyhow::anyhow!("catalog broke"))),
    );
    let yaml = "sqlInclude: [\"sql/**/*.sql\"]\nschemaCatalogPath: missing/schema.json\n";
    let error = check_with_files_sources_and_facts(
        &root,
        &config_yaml(yaml),
        std::slice::from_ref(&sql),
        &sources,
        &broken,
    )
    .unwrap_err()
    .to_string();
    assert!(error.contains("catalog broke"), "{error}");
    let missing = check_with_files_sources_and_facts(
        &root,
        &config_yaml(
            "sqlInclude: [\"sql/**/*.sql\"]\nschemaCatalogPath: schema.json\nrelations: [accounts]\n",
        ),
        std::slice::from_ref(&sql),
        &sources,
        &CheckFactMap::default(),
    )
    .unwrap_err();
    assert!(missing
        .to_string()
        .contains("prepared schema catalog is missing"));
}

#[test]
fn invalid_include_glob_is_a_config_error() {
    let root = fixture("edges");
    let error = check_with_files(
        &root,
        &config_yaml("schemaCatalogPath: schema.json\ninclude: ['[']\n"),
        &[],
    )
    .unwrap_err()
    .to_string();
    assert!(error.contains("invalid glob"), "{error}");
}

#[test]
fn prepared_scans_fail_on_absent_fact_demand_and_keep_sql_opt_in() {
    let root = fixture("deferred");
    let file = root.join("sql/lines.sql");
    let sources = super::super::source_store_for_files(std::slice::from_ref(&file));
    let opts = compile_options(
        &serde_yaml::from_str("schemaCatalogPath: schema.json\nsqlInclude: [sql/**/*.sql]\n")
            .unwrap(),
    )
    .unwrap();
    assert!(
        scan(&root, &opts, std::slice::from_ref(&file), &sources, None)
            .unwrap_err()
            .to_string()
            .contains("prepared PostgreSQL facts are required")
    );
    let mut facts = CheckFactMap::default();
    let catalog = SchemaCatalog::load(&root, "schema.json", &sources).unwrap();
    facts
        .postgres_catalogs_mut()
        .insert("schema.json".into(), Ok(Arc::new(catalog)));
    assert!(scan(
        &root,
        &opts,
        std::slice::from_ref(&file),
        &sources,
        Some(&facts)
    )
    .unwrap_err()
    .to_string()
    .contains("prepared PostgreSQL facts are missing"));
    let config = config_yaml("schemaCatalogPath: schema.json\n");
    let prepared = no_mistakes_core::codebase::postgres::prepare_rule_sql_facts(
        &root,
        &[file],
        sources,
        &config,
        &[RULE_ID],
    )
    .unwrap();
    assert!(prepared.postgres().statements.is_empty());
}
