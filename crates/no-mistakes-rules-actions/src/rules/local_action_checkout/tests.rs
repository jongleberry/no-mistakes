use super::super::tests::{TestActionsHost, TestConfig};
use super::diagnostics_with_files_and_sources;
use no_mistakes_rule_kernel::paths::normalize_path;

fn diagnostics_fixture() -> (std::path::PathBuf, TestConfig, Vec<std::path::PathBuf>) {
    let root =
        normalize_path(&std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(
            "../../test-cases/rules/github-actions-local-action-checkout/fixture/diagnostics",
        ));
    let config = serde_yaml::from_str(include_str!(
        "../../../../../test-cases/rules/github-actions-local-action-checkout/fixture/diagnostics/.no-mistakes.yml"
    ))
    .unwrap();
    let files = [
        "suppression.yml",
        "disabled.yml",
        "shape.yml",
        "malformed.yml",
    ]
    .into_iter()
    .map(|file| root.join(".github/workflows").join(file))
    .collect();
    (root, config, files)
}

#[test]
fn diagnostics_honor_suppression_and_unanalyzable_policy() {
    let (root, mut config, files) = diagnostics_fixture();
    let host = TestActionsHost::new(&root, &config);
    let raw = diagnostics_with_files_and_sources(&host, &files, true).unwrap();
    assert_eq!(raw.findings.len(), 6);
    let visible = diagnostics_with_files_and_sources(&host, &files, false).unwrap();
    assert_eq!(visible.findings.len(), 3);
    for (policy, advisories) in [("advise", 2), ("ignore", 0)] {
        config.rules[0].options = serde_yaml::from_str(&format!("unanalyzable: {policy}")).unwrap();
        let step_host = TestActionsHost::new(&root, &config);
        let output = diagnostics_with_files_and_sources(&step_host, &files, false).unwrap();
        assert_eq!(output.findings.len(), 1);
        assert_eq!(output.findings[0].line, 9);
        assert_eq!(output.advisories.len(), advisories);
    }
}

#[test]
fn options_are_strict_and_custom_messages_apply() {
    let (root, mut config, files) = diagnostics_fixture();
    config.rules[0].message = Some("Check out the action first.".to_owned());
    let host = TestActionsHost::new(&root, &config);
    let output = diagnostics_with_files_and_sources(&host, &files, false).unwrap();
    assert_eq!(output.findings.len(), 3);
    assert!(output.findings.iter().all(|finding| finding
        .message
        .starts_with("Check out the action first. .github/")));
    config.rules[0].options = serde_yaml::from_str("unknownOption: true").unwrap();
    let bad_host = TestActionsHost::new(&root, &config);
    assert!(diagnostics_with_files_and_sources(&bad_host, &files, false).is_err());
}

#[test]
fn missing_source_obeys_unanalyzable_policy() {
    let (root, mut config, _) = diagnostics_fixture();
    let files = vec![root.join(".github/workflows/missing.yml")];
    let host = TestActionsHost::new(&root, &config);
    let output = diagnostics_with_files_and_sources(&host, &files, false).unwrap();
    assert_eq!(output.findings.len(), 1);
    assert!(output.findings[0]
        .message
        .contains("cannot read workflow source"));
    config.rules[0].options = serde_yaml::from_str("unanalyzable: advise").unwrap();
    let advised_host = TestActionsHost::new(&root, &config);
    let output = diagnostics_with_files_and_sources(&advised_host, &files, true).unwrap();
    assert!(output.findings.is_empty());
    assert_eq!(output.advisories.len(), 1);
}

#[test]
fn nonworkflow_sources_are_ignored_and_invalid_policy_is_rejected() {
    let (root, mut config, _) = diagnostics_fixture();
    let files = vec![root.join(".no-mistakes.yml")];
    config.rules[0].include = vec!["**/*".to_owned(), ".no-mistakes.yml".to_owned()];
    let host = TestActionsHost::new(&root, &config);
    let output = diagnostics_with_files_and_sources(&host, &files, false).unwrap();
    assert!(output.findings.is_empty());
    assert!(output.advisories.is_empty());
    config.rules[0].options = serde_yaml::from_str("unanalyzable: unknown").unwrap();
    let bad_host = TestActionsHost::new(&root, &config);
    assert!(diagnostics_with_files_and_sources(&bad_host, &files, false).is_err());
}
