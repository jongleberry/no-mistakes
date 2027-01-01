use super::*;
use no_mistakes_core::config::v2::{
    schema::{RuleDef, RuleScope},
    NoMistakesConfig,
};
use std::path::PathBuf;

// Output cases moved to cli_postgres_snapshot_no_offset. Keep invalid options,
// read errors, and the pre-suppression count below.

fn fixture_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../test-cases/rules/postgres-no-offset")
}

pub(super) fn fixture(scenario: &str) -> PathBuf {
    fixture_root().join("fixture").join(scenario)
}

pub(super) fn config_with_options(yaml: &str) -> NoMistakesConfig {
    let mut config = NoMistakesConfig::default();
    config.rules.push(RuleDef {
        rule: RULE_ID.to_string(),
        scope: Some(RuleScope::Repository),
        options: crate::tests::fixture_rule_options(yaml),
        ..Default::default()
    });
    config
}

#[test]
fn honors_disable_comments() {
    let root = fixture("fail");
    let file = root.join("src/disabled.ts");
    let mut findings = check_with_files(
        &root,
        &config_with_options("{}"),
        std::slice::from_ref(&file),
    )
    .unwrap();
    assert_eq!(findings.len(), 1, "{findings:#?}");
    let sources = super::super::source_store_for_files(std::slice::from_ref(&file));
    no_mistakes_core::codebase::rules::suppress_rule_findings_with_sources(
        &root,
        &mut findings,
        &sources,
    );
    assert!(findings.is_empty(), "{findings:#?}");
}

#[test]
fn invalid_include_glob_errors() {
    let root = fixture("fail");
    let error = check_with_files(
        &root,
        &config_with_options("include: ['[']"),
        &[root.join("src/query.ts")],
    )
    .expect_err("invalid glob");
    assert!(error.to_string().contains("invalid glob"), "{error}");
}

#[test]
fn invalid_exclude_glob_errors() {
    let root = fixture("fail");
    let error = check_with_files(
        &root,
        &config_with_options("exclude: ['[']"),
        &[root.join("src/query.ts")],
    )
    .expect_err("invalid glob");
    assert!(error.to_string().contains("invalid glob"), "{error}");
}

#[test]
fn missing_source_file_errors() {
    let root = fixture("fail");
    let missing = root.join("src/does-not-exist.ts");
    let error = check_with_files(&root, &config_with_options("{}"), &[missing]).expect_err("read");
    assert!(error.to_string().contains("failed to read"), "{error}");
}

#[test]
fn invalid_utf8_executor_source_still_reports_offset() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/postgres-no-offset/invalid-utf8");
    let file = root.join("src/query.ts");
    let findings = check_with_files(
        &root,
        &config_with_options("importSpecifier: '@example/db'"),
        std::slice::from_ref(&file),
    )
    .expect("lossy read");
    assert!(
        findings
            .iter()
            .any(|finding| finding.target.as_deref() == Some("offset")),
        "{findings:?}"
    );
}
