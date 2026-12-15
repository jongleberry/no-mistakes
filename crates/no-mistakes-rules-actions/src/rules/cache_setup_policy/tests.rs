use super::super::tests::{discover_yaml_and_files, TestActionsHost, TestConfig};
use super::diagnostics_with_files_and_sources;
use crate::cache_setup_policy::{validate_options, Options, RULE_ID};
use no_mistakes_rule_kernel::paths::normalize_path;
use std::path::PathBuf;

#[test]
fn diagnostics_scan_unavailable_saved_fixture_and_validate_options() {
    assert!(validate_options(Options::default()).is_err());

    let fixture_root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/github-actions-cache-setup-policy");
    let root = normalize_path(&fixture_root.join("fixture/unavailable"));
    let config: TestConfig = serde_yaml::from_str(
        &std::fs::read_to_string(fixture_root.join("configs/report.yml")).unwrap(),
    )
    .unwrap();
    let files = discover_yaml_and_files(&root);
    let host = TestActionsHost::new(&root, &config);
    let output = diagnostics_with_files_and_sources(&host, &files, false).unwrap();
    assert_eq!(output.findings.len(), 2);
    assert!(output.findings.iter().all(|row| row.rule == RULE_ID));
    assert!(output
        .findings
        .iter()
        .all(|row| row.target.as_deref() == Some("unanalyzable")));
}
