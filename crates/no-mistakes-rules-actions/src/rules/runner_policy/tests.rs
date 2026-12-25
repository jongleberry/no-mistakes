use super::super::tests::{
    discover_yaml_and_files, rule_fixture_root, TestActionsHost, TestConfig,
};
use super::*;
use no_mistakes_rule_kernel::config::rules::RuleDef;

fn rule_def(options: &str) -> RuleDef {
    serde_yaml::from_str(&format!(
        "rule: {RULE_ID}\nscope: repository\noptions: {options}\n"
    ))
    .unwrap()
}

#[test]
fn adapter_forwards_options_validation_and_custom_messages() {
    assert!(validate_rule(&rule_def("{}")).is_ok());
    assert!(validate_rule(&rule_def("{ unknownField: true }")).is_err());

    let root = rule_fixture_root(RULE_ID).join("main");
    let config_path = rule_fixture_root(RULE_ID)
        .parent()
        .unwrap()
        .join("configs/default.yml");
    let mut config: TestConfig =
        serde_yaml::from_str(&std::fs::read_to_string(config_path).unwrap()).unwrap();
    let files = discover_yaml_and_files(&root);
    let findings =
        diagnostics_with_files_and_sources(&TestActionsHost::new(&root, &config), &files, false)
            .unwrap()
            .findings;
    assert!(!findings.is_empty());

    config.rules[0].message = Some("custom runner message".into());
    let custom =
        diagnostics_with_files_and_sources(&TestActionsHost::new(&root, &config), &files, false)
            .unwrap()
            .findings;
    assert_eq!(custom.len(), findings.len());
    for (custom, plain) in custom.iter().zip(&findings) {
        assert_eq!(
            custom.message,
            format!("custom runner message: {}", plain.message)
        );
    }
}

#[test]
fn excluded_missing_workflow_selectors_stay_out_of_scope_for_present_and_absent_files() {
    let fixture_root = rule_fixture_root(RULE_ID);
    let config_dir = fixture_root.parent().unwrap().join("configs");
    for config_name in ["excluded-scope.yml", "excluded-scope-include.yml"] {
        let config: TestConfig =
            serde_yaml::from_str(&std::fs::read_to_string(config_dir.join(config_name)).unwrap())
                .unwrap();
        for variant in ["excluded-scope-present", "excluded-scope-absent"] {
            let root = fixture_root.join(variant);
            let mut files = vec![root.join(".github/workflows/ci.yml")];
            let legacy = root.join(".github/workflows/legacy.yml");
            if legacy.exists() {
                files.push(legacy);
            }
            let host = TestActionsHost::new(&root, &config);
            let (diag, bare_covered) = diagnostics_with_coverage(&host, &files, false).unwrap();
            assert!(
                diag.findings.is_empty(),
                "{config_name} / {variant}: {:?}",
                diag.findings
            );
            assert_eq!(
                bare_covered,
                variant == "excluded-scope-absent",
                "{config_name} / {variant}"
            );
        }
    }

    let absent_root = fixture_root.join("excluded-scope-absent");
    let files = vec![absent_root.join(".github/workflows/ci.yml")];
    let in_scope_missing: TestConfig = serde_yaml::from_str(
        r#"
rules:
  - rule: github-actions-runner-policy
    scope: repository
    exclude:
      - ".github/workflows/legacy.yml"
    options:
      allowedLabels: [fleet-large]
      requiredJobs:
        "ci.yml:build": fleet-large
        "legacy.yml:old-build": fleet-large
        "missing.yml:build": fleet-large
        "missing-bare": fleet-large
      exactLabelJobs:
        fleet-large:
          - ci.yml:build
          - legacy.yml:old-deploy
          - missing.yml:deploy
"#,
    )
    .unwrap();
    let host = TestActionsHost::new(&absent_root, &in_scope_missing);
    let (diag, bare_covered) = diagnostics_with_coverage(&host, &files, false).unwrap();
    assert!(bare_covered);
    let reported: Vec<_> = diag
        .findings
        .iter()
        .map(|f| (f.file.as_str(), f.target.as_deref()))
        .collect();
    assert_eq!(
        reported,
        vec![
            (".github/workflows", Some("missing-bare")),
            (".github/workflows/missing.yml", Some("deploy")),
            (".github/workflows/missing.yml", Some("build")),
        ]
    );

    let mistyped_selector: TestConfig = serde_yaml::from_str(
        r#"
rules:
  - rule: github-actions-runner-policy
    scope: repository
    options:
      allowedLabels: [fleet-large]
      requiredJobs:
        "ci.yml:build": fleet-large
        "ci.ym:build": fleet-large
      exactLabelJobs:
        fleet-large:
          - ci.yml:build
          - ci.ym:deploy
"#,
    )
    .unwrap();
    let host = TestActionsHost::new(&absent_root, &mistyped_selector);
    let (mistyped_diag, _) = diagnostics_with_coverage(&host, &files, false).unwrap();
    let mistyped_reported: Vec<_> = mistyped_diag
        .findings
        .iter()
        .map(|f| (f.file.as_str(), f.target.as_deref()))
        .collect();
    assert_eq!(
        mistyped_reported,
        vec![
            (".github/workflows/ci.ym", Some("deploy")),
            (".github/workflows/ci.ym", Some("build")),
        ]
    );
}
