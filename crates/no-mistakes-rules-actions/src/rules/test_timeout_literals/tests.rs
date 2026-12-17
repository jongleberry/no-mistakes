use super::super::tests::{rule_fixture_root, TestActionsHost, TestConfig};
use super::{check_file, check_with_files_and_sources};
use crate::test_timeout_literals::{compile_allow, Options, RULE_ID};
use no_mistakes_rule_kernel::paths::normalize_path;
use std::path::{Path, PathBuf};

fn fixture(name: &str) -> PathBuf {
    normalize_path(&rule_fixture_root(RULE_ID).join(name))
}

fn dispatch_files(root: &Path) -> Vec<PathBuf> {
    [
        ".github/workflows/ci.test.mts",
        ".github/workflows/ordinary.mts",
        "scripts/timeout.mts",
    ]
    .into_iter()
    .map(|file| root.join(file))
    .collect()
}

fn config(name: &str) -> TestConfig {
    let path = rule_fixture_root(RULE_ID)
        .parent()
        .unwrap()
        .join("configs")
        .join(name);
    serde_yaml::from_str(&std::fs::read_to_string(path).unwrap()).unwrap()
}

#[test]
fn deferred_suppression_still_emits_disabled_file() {
    let root = fixture("file-disabled");
    let path = root.join(".github/workflows/ci.test.mts");
    let cfg = TestConfig::default();
    let host = TestActionsHost::new(&root, &cfg);
    let opts = compile_allow(&Options::default().allow);
    let findings = check_file(&host, &path, &opts, true);
    assert_eq!(findings.len(), 1, "{findings:?}");
    assert_eq!(findings[0].line, 2);
}

#[test]
fn unreadable_test_is_skipped() {
    let root = fixture("pass");
    let path = root.join(".github/workflows/missing.test.mts");
    let cfg = TestConfig::default();
    let host = TestActionsHost::new(&root, &cfg);
    let opts = compile_allow(&Options::default().allow);
    assert!(check_file(&host, &path, &opts, false).is_empty());
}

#[test]
fn default_and_custom_globs_select_only_their_workflow_files() {
    let root = fixture("3304-dispatch");
    let all_files = dispatch_files(&root);
    let default_cfg = config("default.yml");
    let default_host = TestActionsHost::new(&root, &default_cfg);
    let default_findings = check_with_files_and_sources(&default_host, &all_files, false).unwrap();
    assert_eq!(default_findings.len(), 1, "{default_findings:?}");
    assert_eq!(default_findings[0].file, ".github/workflows/ci.test.mts");

    let custom_cfg = config("3304-custom.yml");
    let custom_host = TestActionsHost::new(&root, &custom_cfg);
    let custom_findings = check_with_files_and_sources(&custom_host, &all_files, false).unwrap();
    assert_eq!(custom_findings.len(), 1, "{custom_findings:?}");
    assert_eq!(custom_findings[0].file, "scripts/timeout.mts");
}

#[test]
fn reasoned_allow_suppresses_match_without_a_legacy_stale_reporter() {
    let root = fixture("3304-dispatch");
    let all_files = dispatch_files(&root);
    let allowed_cfg = config("3304-allow.yml");
    let allowed_host = TestActionsHost::new(&root, &allowed_cfg);
    assert!(
        check_with_files_and_sources(&allowed_host, &all_files, false)
            .unwrap()
            .is_empty()
    );

    let stale_cfg = config("3304-stale.yml");
    let stale_host = TestActionsHost::new(&root, &stale_cfg);
    let findings = check_with_files_and_sources(&stale_host, &all_files, false).unwrap();
    assert_eq!(findings.len(), 1, "{findings:?}");
    assert!(findings.iter().any(|finding| finding
        .message
        .contains("duplicates a timeout-minutes value")));
    assert!(findings
        .iter()
        .all(|finding| !finding.message.contains("stale")));
}
