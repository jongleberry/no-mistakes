use crate::codebase::rules::{
    disable_directive_audit::PreparedDisableDirectives, source_store_for_files,
};
use crate::config::v2::NoMistakesConfig;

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
        PreparedDisableDirectives::prepare(&root, &config, &[outside], &sources).unwrap();
    assert!(prepared.baseline_paths_for_test().is_empty());
    assert_eq!(sources.physical_read_count(), 0);
}

#[test]
fn runner_scope_audit_skips_outside_workflow_without_reading() {
    let root = crate::test_support::rule_fixture_root("github-actions-runner-policy")
        .join("symlink-root")
        .canonicalize()
        .unwrap();
    let path = root.join(".github/workflows/outside.yml");
    let config: NoMistakesConfig = serde_yaml::from_str(
        "rules:\n  - rule: github-actions-runner-policy\n    scope: repository\n",
    )
    .unwrap();
    let sources = source_store_for_files(std::slice::from_ref(&path));
    let prepared = PreparedDisableDirectives::prepare(&root, &config, &[path], &sources).unwrap();
    assert_eq!(sources.physical_read_count(), 0);
    assert!(prepared.findings(&[]).is_empty());
}
