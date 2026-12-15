use super::*;
use crate::config::v2::{
    schema::{RuleDef, RuleScope},
    NoMistakesConfig,
};
use std::path::PathBuf;

fn fixture(name: &str) -> PathBuf {
    crate::codebase::ts_resolver::normalize_path(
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
            options: crate::codebase::postgres::tests::fixture_rule_options(yaml),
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
        &crate::codebase::check_facts::CheckFactMap::default(),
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
fn rejects_unknown_unanalyzable_sql() {
    let error = compile_options(&Options {
        unanalyzable_sql: "fial".into(),
        ..Default::default()
    })
    .err()
    .expect("mode");
    assert!(error.to_string().contains("unanalyzableSql"), "{error}");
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
        let observer = crate::diagnostics::InvocationObserver::new(true);
        let findings = crate::diagnostics::with_observer(Some(observer.clone()), || {
            check_with_files(&root, &config, &files).unwrap()
        });
        assert_eq!(
            observer.snapshot().work["postgres.trigger.timeline_builds"],
            1
        );
        let sources = super::super::source_store_for_files(&files);
        let observer = crate::diagnostics::InvocationObserver::new(true);
        let unprepared = crate::diagnostics::with_observer(Some(observer.clone()), || {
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
fn include_exclude_and_option_overrides() {
    let root = fixture("fail");
    let sql = root.join("sql/001.sql");
    let error = check_with_files(&root, &config_yaml("exclude: ['[']"), &[sql]).expect_err("glob");
    assert!(error.to_string().contains("invalid glob"), "{error}");
    let compiled = compile_options(&Options {
        sql_include: vec!["migrations/**/*.sql".into()],
        import_specifier: "@other/db".into(),
        executor_names: vec!["run".into()],
        unanalyzable_sql: "ignore".into(),
        scan_embedded: false,
        check_convergence: false,
        check_volatility: false,
        check_arbiter: false,
        check_triggers: false,
        check_generated: false,
        replay_safe_trigger_functions: vec!["audit".into()],
        trigger_written_columns: [("audit".into(), vec!["id".into()])].into(),
        ..Default::default()
    })
    .unwrap();
    assert!(!compiled.fail_unanalyzable);
    assert!(!compiled.policy.scans_embedded());
    assert_eq!(compiled.schema.sql_include, ["migrations/**/*.sql"]);
    assert_eq!(compiled.embedded.import_specifier, "@other/db");
    assert_eq!(compiled.embedded.executor_names, ["run"]);
    assert!(
        compile_options(&Options {
            unanalyzable_sql: "fail".into(),
            ..Default::default()
        })
        .unwrap()
        .fail_unanalyzable
    );
}
