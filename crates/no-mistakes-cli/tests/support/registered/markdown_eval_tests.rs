use crate::{codebase, config};
use codebase::rules::{source_store_for_files, RuleFinding};
use codebase::ts_source::{discover_files, relative_slash_path};
use config::v2::{
    schema::{RuleDef, RuleScope},
    NoMistakesConfig,
};
use no_mistakes_register_quality::markdown::eval_tests::check_with_files_and_sources;
use no_mistakes_rules_quality::markdown_eval_tests::{Options, RULE_ID};
use std::path::{Path, PathBuf};

fn check_with_files(
    root: &Path,
    config: &NoMistakesConfig,
    files: &[PathBuf],
) -> anyhow::Result<Vec<RuleFinding>> {
    let sources = source_store_for_files(files);
    check_with_files_and_sources(root, config, files, &sources)
}

fn fixture(name: &str) -> PathBuf {
    codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-cases/rules/markdown-eval-tests/fixture")
            .join(name),
    )
}

fn config() -> NoMistakesConfig {
    NoMistakesConfig {
        rules: vec![RuleDef {
            rule: RULE_ID.to_string(),
            scope: Some(RuleScope::Repository),
            options: serde_yaml::from_str("include: [\"**/*.test.mts\"]\n").unwrap(),
            ..Default::default()
        }],
        ..Default::default()
    }
}

#[test]
fn unreadable_eval_candidates_are_skipped() {
    let root = fixture("fail");
    let files = vec![root.join("missing.test.mts")];
    let findings = check_with_files(&root, &config(), &files).unwrap();
    assert!(findings.is_empty(), "{findings:?}");
}

#[test]
fn option_defaults_are_empty() {
    let opts = Options::default();
    assert!(opts.include.is_empty());
    assert!(opts.allow.is_empty());
}

#[test]
fn unselected_and_unreadable_allow_entries_are_not_stale() {
    let root = fixture("fail");
    let mut config = config();
    config.rules[0].options = serde_yaml::from_str(
        "include: ['**/*.test.mts']\nallow: [missing.test.mts, excluded.test.mts]",
    )
    .unwrap();
    let findings = check_with_files(&root, &config, &[root.join("missing.test.mts")]).unwrap();
    assert!(findings.is_empty(), "{findings:?}");
}

#[test]
fn scan_reports_eval_findings_suppresses_allowed_and_flags_stale_allow_entries() {
    let fail_root = fixture("fail");
    let eval_file = discover_files(&fail_root, &[])
        .into_iter()
        .find(|p| p.to_string_lossy().ends_with(".test.mts"))
        .unwrap();
    let rel = relative_slash_path(&fail_root, &eval_file);
    let findings =
        check_with_files(&fail_root, &config(), std::slice::from_ref(&eval_file)).unwrap();
    assert_eq!(findings.len(), 1, "{findings:?}");

    let mut allowed = config();
    allowed.rules[0].options =
        serde_yaml::from_str(&format!("include: ['**/*.test.mts']\nallow: ['{rel}']")).unwrap();
    assert!(check_with_files(&fail_root, &allowed, &[eval_file])
        .unwrap()
        .is_empty());

    let pass_root = fixture("pass");
    let pass_file = discover_files(&pass_root, &[])
        .into_iter()
        .find(|p| p.to_string_lossy().ends_with(".test.mts"))
        .unwrap();
    let pass_rel = relative_slash_path(&pass_root, &pass_file);
    let mut stale = config();
    stale.rules[0].options = serde_yaml::from_str(&format!(
        "include: ['**/*.test.mts']\nallow: ['{pass_rel}']"
    ))
    .unwrap();
    let stale_findings = check_with_files(&pass_root, &stale, &[pass_file]).unwrap();
    assert_eq!(stale_findings.len(), 1, "{stale_findings:?}");
    assert_eq!(stale_findings[0].file, ".no-mistakes.yml");
    assert_eq!(
        stale_findings[0].message,
        format!("stale markdown-eval-tests allow entry: {pass_rel}; nothing needs it, so remove the entry")
    );
}
