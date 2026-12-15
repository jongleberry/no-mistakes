use super::super::tests::{rule_fixture_root, TestActionsHost, TestConfig};
use super::*;

#[test]
fn non_workflow_and_excluded_native_suffixes_stay_ignored_without_disk_reads() {
    let fixture_root = rule_fixture_root(RULE_ID).join("main");
    let config: TestConfig = serde_yaml::from_str(
        r#"
rules:
  - rule: github-actions-runner-policy
    scope: repository
    exclude:
      - ".github/workflows/ignored.yml"
      - "docs/**"
"#,
    )
    .unwrap();
    let non_workflow = fixture_root.join(".github/workflows/sub/nested.yml");
    let action_file = fixture_root.join(".github/actions/local/action.yml");
    let excluded = fixture_root.join(".github/workflows/ignored.yml");
    let docs_yaml = fixture_root.join("docs/guide.yml");
    let files = vec![
        non_workflow.clone(),
        action_file.clone(),
        excluded.clone(),
        docs_yaml.clone(),
    ];
    let host = TestActionsHost::new(&fixture_root, &config);
    let (diag, bare_covered) = diagnostics_with_coverage(&host, &files, false).unwrap();
    assert!(!bare_covered);
    assert!(diag.findings.is_empty());
    assert!(diag.advisories.is_empty());
    assert_eq!(host.physical_read_count(), 0);
}
