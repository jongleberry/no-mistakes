use super::scan::{scan_scopes, ScanResult, UNUSED_DISABLE_DIRECTIVE};
use super::scopes::FileCommentScope;
use super::selector_exclusions::SelectorExclusions;
use crate::codebase::rules::source_access::source_store_for_files;
use std::collections::{BTreeMap, BTreeSet};

#[test]
fn missing_guarded_workflow_reports_a_read_failure_only_during_hygiene_audits() {
    let root = super::tests::root();
    let path = root.join(".github/workflows/missing.yml");
    let sources = source_store_for_files(std::slice::from_ref(&path));
    sources.guard_workflows([path.clone()]);
    let scopes = BTreeMap::from([(path, FileCommentScope::default())]);
    let exclusions = SelectorExclusions::default();

    let ScanResult {
        comments,
        read_failures: failures,
        ..
    } = scan_scopes(
        &root,
        &exclusions,
        &scopes,
        &sources,
        true,
        None,
        &BTreeSet::new(),
    );
    assert!(comments.is_empty());
    assert_eq!(failures.len(), 1);
    assert_eq!(failures[0].rule, UNUSED_DISABLE_DIRECTIVE);
    assert_eq!(failures[0].file, ".github/workflows/missing.yml");

    let ScanResult {
        comments,
        read_failures: failures,
        ..
    } = scan_scopes(
        &root,
        &exclusions,
        &scopes,
        &sources,
        false,
        None,
        &BTreeSet::new(),
    );
    assert!(comments.is_empty());
    assert!(failures.is_empty());
    assert_eq!(sources.physical_read_count(), 0);
}

#[cfg(unix)]
#[test]
fn runner_scope_audit_omits_outside_workflow_symlink_from_baseline_paths() {
    let root = crate::test_support::rule_fixture_root("github-actions-runner-policy")
        .join("symlink-root")
        .canonicalize()
        .unwrap();
    let outside = root.join(".github/workflows/outside.yml");
    let config: crate::config::v2::NoMistakesConfig = serde_yaml::from_str(
        "baselineRatchet: .no-mistakes-baseline.json\nrules:\n  - rule: github-actions-runner-policy\n    scope: repository\n",
    )
    .unwrap();
    let sources = source_store_for_files(std::slice::from_ref(&outside));
    let prepared =
        super::PreparedDisableDirectives::prepare(&root, &config, &[outside], &sources).unwrap();
    assert!(prepared.baseline_paths.is_empty());
    assert_eq!(sources.physical_read_count(), 0);
}

#[test]
fn ratchet_baseline_paths_exclude_unreadable_files_with_read_failures() {
    let root = super::tests::root();
    let unreadable = root.join("missing.sql");
    let readable = root.join("source.sql");
    let files = vec![unreadable.clone(), readable.clone()];
    let config: crate::config::v2::NoMistakesConfig = serde_yaml::from_str(
        "baselineRatchet: .no-mistakes-baseline.json\nrules:\n  - rule: postgres-no-offset\n    enabled: false\n    scope: repository\n    include: ['*.sql']\n",
    )
    .unwrap();
    let sources = source_store_for_files(&files);
    let prepared =
        super::PreparedDisableDirectives::prepare(&root, &config, &files, &sources).unwrap();
    assert_eq!(prepared.read_failures.len(), 1);
    assert!(!prepared.baseline_paths.contains(&unreadable));
    assert!(prepared.baseline_paths.contains(&readable));
}
