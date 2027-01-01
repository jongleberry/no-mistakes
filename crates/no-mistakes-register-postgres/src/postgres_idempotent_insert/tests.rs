use super::*;
use no_mistakes_core::config::v2::{
    schema::{RuleDef, RuleScope},
    NoMistakesConfig,
};
use std::path::PathBuf;

fn fixture(name: &str) -> PathBuf {
    no_mistakes_core::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-cases/rules/postgres-idempotent-insert/fixture")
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

fn default_config() -> NoMistakesConfig {
    config_yaml("sqlInclude: [\"sql/**/*.sql\"]")
}

#[test]
fn prepared_embedded_facts_missing_errors() {
    let root = fixture("fail");
    let file = root.join("src/query.ts");
    let sources = super::super::source_store_for_files(std::slice::from_ref(&file));
    let error = check_with_files_sources_and_facts(
        &root,
        &default_config(),
        std::slice::from_ref(&file),
        &sources,
        &no_mistakes_core::codebase::check_facts::CheckFactMap::default(),
    )
    .expect_err("embedded facts");
    assert!(error.to_string().contains("prepared"), "{error}");
}

#[test]
fn missing_source_file_errors() {
    let root = fixture("fail");
    let missing = root.join("sql/does-not-exist.sql");
    for policy in ["report", "ignore"] {
        let config = config_yaml(&format!(
            "sqlInclude: ['sql/**/*.sql']\nunanalyzable: {policy}"
        ));
        // SQL recovery policy does not turn a standalone source read error into clean input.
        let error =
            check_with_files(&root, &config, std::slice::from_ref(&missing)).expect_err("read");
        assert!(
            error.to_string().contains("failed to collect PostgreSQL"),
            "{error}"
        );
    }
}

#[test]
fn invalid_include_glob_errors() {
    let root = fixture("fail");
    let error = check_with_files(
        &root,
        &config_yaml("include: ['[']"),
        &[root.join("sql/001.sql")],
    )
    .expect_err("glob");
    assert!(error.to_string().contains("invalid glob"), "{error}");
}

#[test]
fn embedded_queries_build_one_trigger_timeline_on_both_fact_paths() {
    for state in ["live", "dropped", "replaced"] {
        let root = fixture(&format!("embedded-trigger-final-{state}"));
        let files = [
            root.join("app/q.ts"),
            root.join("lib/q.ts"),
            root.join("sql/001.sql"),
        ];
        let config = config_yaml(
            "sqlInclude: ['sql/**/*.sql']\nimportSpecifier: '@example/db'\nexecutorNames: [query]",
        );
        let observer = no_mistakes_core::diagnostics::InvocationObserver::new(true);
        let findings = no_mistakes_core::diagnostics::with_observer(Some(observer.clone()), || {
            check_with_files(&root, &config, &files).unwrap()
        });
        assert_eq!(
            observer.snapshot().work["postgres.trigger.timeline_builds"],
            1
        );
        let sources = super::super::source_store_for_files(&files);
        let observer = no_mistakes_core::diagnostics::InvocationObserver::new(true);
        let unprepared =
            no_mistakes_core::diagnostics::with_observer(Some(observer.clone()), || {
                check_with_files_and_sources(&root, &config, &files, &sources).unwrap()
            });
        assert_eq!(
            observer.snapshot().work["postgres.trigger.timeline_builds"],
            1
        );
        assert_eq!(unprepared, findings, "{state}");
    }
}

#[test]
fn invalid_exclude_glob_errors() {
    let root = fixture("fail");
    let sql = root.join("sql/001.sql");
    let error = check_with_files(&root, &config_yaml("exclude: ['[']"), &[sql]).expect_err("glob");
    assert!(error.to_string().contains("invalid glob"), "{error}");
}

#[test]
fn complete_catalog_parity_and_rejection_hold_on_prepared_and_unprepared_paths() {
    let root = fixture("parity-suite");
    let files = [
        root.join("schema.json"),
        root.join("sql/001_batch.sql"),
        root.join("sql/002_batch.sql"),
    ];
    let config = config_yaml(
        "schemaCatalogPath: schema.json\nsqlInclude: ['sql/**/*.sql']\nreplaySafeTriggerFunctions: [fn_stamp_updated_at, TouchOrderItems]\ntriggerWrittenColumns:\n  fn_stamp_updated_at: [updated_at]",
    );
    let prepared = check_with_files(&root, &config, &files).unwrap();
    let sources = super::super::source_store_for_files(&files);
    let unprepared = check_with_files_and_sources(&root, &config, &files, &sources).unwrap();
    assert_eq!(unprepared, prepared);
    assert_eq!(prepared.len(), 8, "{prepared:#?}");

    let ordering_root = fixture("catalog-ordering");
    let ordering_files = [
        ordering_root.join("schema.json"),
        ordering_root.join("sql/001.sql"),
    ];
    let ordering_sources = super::super::source_store_for_files(&ordering_files);
    let ordering_cfg = config_yaml("schemaCatalogPath: schema.json\nsqlInclude: ['sql/**/*.sql']");
    for err in [
        check_with_files(&ordering_root, &ordering_cfg, &ordering_files).unwrap_err(),
        check_with_files_and_sources(
            &ordering_root,
            &ordering_cfg,
            &ordering_files,
            &ordering_sources,
        )
        .unwrap_err(),
    ] {
        assert!(err.to_string().contains("ordering-only coverage"), "{err}");
    }

    let missing_cfg = config_yaml("schemaCatalogPath: missing.json\nsqlInclude: ['sql/**/*.sql']");
    assert!(check_with_files_and_sources(
        &ordering_root,
        &missing_cfg,
        &ordering_files,
        &ordering_sources,
    )
    .is_err());

    let inherited_ordering_cfg = config_yaml(
        "schemaCatalogPath: schema.json\nsqlInclude: ['sql/**/*.sql']\nsqlIncludeLocked: true",
    );
    assert!(
        check_with_files(&ordering_root, &inherited_ordering_cfg, &ordering_files)
            .unwrap()
            .is_empty()
    );
    assert!(check_with_files_and_sources(
        &ordering_root,
        &inherited_ordering_cfg,
        &ordering_files,
        &ordering_sources,
    )
    .unwrap()
    .is_empty());
}
