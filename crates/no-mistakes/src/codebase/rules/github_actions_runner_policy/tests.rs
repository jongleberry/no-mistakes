use super::*;
use crate::codebase::ts_source::FileInventory;
use crate::config::v2::schema::RuleDef;
use std::sync::Arc;

fn rule_def(options: serde_json::Value) -> RuleDef {
    serde_json::from_value(serde_json::json!({
        "rule": RULE_ID,
        "scope": "repository",
        "options": options
    }))
    .unwrap()
}

#[test]
fn adapter_forwards_options_validation_and_custom_messages() {
    assert!(validate_rule(&rule_def(serde_json::json!({}))).is_ok());
    assert!(validate_rule(&rule_def(serde_json::json!({ "unknownField": true }))).is_err());

    let root = crate::test_support::rule_fixture_root(RULE_ID).join("main");
    let config_path = crate::test_support::rule_fixture_root(RULE_ID)
        .parent()
        .unwrap()
        .join("configs/default.yml");
    let mut config: NoMistakesConfig =
        serde_yaml::from_str(&std::fs::read_to_string(config_path).unwrap()).unwrap();
    let findings = check(&root, &config).unwrap();
    assert!(!findings.is_empty());

    config.rules[0].message = Some("custom runner message".into());
    let custom = check(&root, &config).unwrap();
    assert_eq!(custom.len(), findings.len());
    assert!(custom.iter().all(|f| f.message == "custom runner message"));
}

#[test]
fn excluded_missing_workflow_selectors_stay_out_of_scope_for_present_and_absent_files() {
    let fixture_root = crate::test_support::rule_fixture_root(RULE_ID);
    let config_dir = fixture_root.parent().unwrap().join("configs");
    for config_name in ["excluded-scope.yml", "excluded-scope-include.yml"] {
        let config: NoMistakesConfig = serde_yaml::from_str(
            &std::fs::read_to_string(config_dir.join(config_name)).unwrap(),
        )
        .unwrap();
        for variant in ["excluded-scope-present", "excluded-scope-absent"] {
            let root = fixture_root.join(variant);
            let mut files = vec![root.join(".github/workflows/ci.yml")];
            let legacy = root.join(".github/workflows/legacy.yml");
            if legacy.exists() {
                files.push(legacy);
            }
            let sources = SourceStore::new(Arc::new(FileInventory::from_paths(&files)));
            let (diag, bare_covered) =
                diagnostics_with_coverage(&root, &config, &files, &sources, false).unwrap();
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
    let sources = SourceStore::new(Arc::new(FileInventory::from_paths(&files)));
    let in_scope_missing: NoMistakesConfig = serde_yaml::from_str(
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
    let (diag, bare_covered) =
        diagnostics_with_coverage(&absent_root, &in_scope_missing, &files, &sources, false)
            .unwrap();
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

    let mistyped_selector: NoMistakesConfig = serde_yaml::from_str(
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
    let (mistyped_diag, _) =
        diagnostics_with_coverage(&absent_root, &mistyped_selector, &files, &sources, false)
            .unwrap();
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
