use super::diagnostics_with_files_and_sources;
use crate::no_poll_wait_job::RULE_ID;
use crate::rules::tests::{rule_fixture_root, TestActionsHost, TestConfig};
use no_mistakes_rule_kernel::config::analysis_policy::Unanalyzable;
use no_mistakes_rule_kernel::config::rules::{RuleDef, RuleScope};
use no_mistakes_rule_kernel::paths::normalize_path;

#[test]
fn blank_poll_commands_are_configuration_errors() {
    let mut config = TestConfig::default();
    config.rules.push(RuleDef {
        rule: RULE_ID.to_string(),
        scope: Some(RuleScope::Repository),
        options: serde_yaml::from_str("pollCommands: ['  ']").unwrap(),
        ..Default::default()
    });
    let host = TestActionsHost::new(std::path::Path::new("."), &config);
    let error = diagnostics_with_files_and_sources(&host, &[], false)
        .err()
        .expect("expected config error");
    assert!(error.to_string().contains("must name a command"), "{error}");
}

#[test]
fn empty_poll_commands_still_diagnose_invalid_selected_yaml() {
    let root = normalize_path(&rule_fixture_root("github-actions-invalid-yaml"));
    let config_path = rule_fixture_root(RULE_ID)
        .parent()
        .unwrap()
        .join("configs/unconfigured.yml");
    let mut config: TestConfig =
        serde_yaml::from_str(&std::fs::read_to_string(config_path).unwrap()).unwrap();
    config.rules[0].options = serde_yaml::from_str("pollCommands: []").unwrap();
    let files = ["broken.yml", "control.yml"].map(|name| root.join(".github/workflows").join(name));
    for (policy, findings, advisories) in
        [(Unanalyzable::Report, 1, 0), (Unanalyzable::Advise, 0, 1)]
    {
        config.unanalyzable = Some(policy);
        let host = TestActionsHost::new(&root, &config);
        let output = diagnostics_with_files_and_sources(&host, &files, false).unwrap();
        assert_eq!(
            (output.findings.len(), output.advisories.len()),
            (findings, advisories)
        );
        for row in output.findings.iter().chain(&output.advisories) {
            assert_eq!(row.file, ".github/workflows/broken.yml");
            assert_eq!((row.line, row.target.as_deref()), (3, Some("unanalyzable")));
        }
    }
}
