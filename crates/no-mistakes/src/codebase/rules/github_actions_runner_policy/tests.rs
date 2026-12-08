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
fn options_validation_accepts_valid_and_rejects_invalid_inputs() {
    assert!(validate_rule(&rule_def(serde_json::json!({}))).is_ok());
    assert!(validate_rule(&rule_def(serde_json::json!({
        "allowedLabels": ["fleet-small"],
        "requiredJobs": { ".github/workflows/ci.yml:build": "fleet-small", "deploy": "fleet-small" },
        "exactLabelJobs": { "fleet-small": [".github/workflows/ci.yml:build", "nightly.yml:eval"] },
        "restrictedLabels": { "fleet-small": { "disallowServices": true, "disallowedActionPrefixes": ["docker://"] } },
        "excludePaths": [".github/workflows/excluded.yml"]
    })))
    .is_ok());

    for invalid in [
        serde_json::json!({ "allowedLabels": [] }),
        serde_json::json!({ "allowedLabels": ["  "] }),
        serde_json::json!({ "requiredJobs": { " ": "fleet-small" } }),
        serde_json::json!({ "requiredJobs": { "ci.yml:": "fleet-small" } }),
        serde_json::json!({ "requiredJobs": { "build": " " } }),
        serde_json::json!({ "exactLabelJobs": { " ": ["ci.yml:build"] } }),
        serde_json::json!({ "exactLabelJobs": { "fleet-small": ["build"] } }),
        serde_json::json!({ "exactLabelJobs": { "fleet-small": ["sub/ci.yml:build"] } }),
        serde_json::json!({ "restrictedLabels": { " ": { "disallowServices": true } } }),
        serde_json::json!({ "restrictedLabels": { "fleet-small": { "disallowedActionPrefixes": [" "] } } }),
        serde_json::json!({ "excludePaths": ["[unclosed"] }),
        serde_json::json!({ "unknownField": true }),
    ] {
        assert!(
            validate_rule(&rule_def(invalid.clone())).is_err(),
            "{invalid}"
        );
    }
    for conflict in [
        serde_json::json!({ "requiredJobs": { ".github/workflows/ci.yml:build": "fleet-large", "ci.yml:build": "fleet-small" } }),
        serde_json::json!({ "exactLabelJobs": { " fleet-small": ["ci.yml:build"], "fleet-small": [] } }),
        serde_json::json!({ "exactLabelJobs": { "FLEET-SMALL": ["ci.yml:build"], "fleet-small": ["ci.yml:build"] } }),
        serde_json::json!({ "restrictedLabels": { " fleet-small": { "disallowServices": true }, "fleet-small": {} } }),
        serde_json::json!({ "restrictedLabels": { "FLEET-SMALL": { "disallowServices": true }, "fleet-small": {} } }),
    ] {
        assert!(
            validate_rule(&rule_def(conflict.clone())).is_err(),
            "{conflict}"
        );
    }
    assert!(validate_rule(&rule_def(serde_json::json!({ "requiredJobs": { ".github/workflows/ci.yml:build": "fleet-small", "ci.yml:build": "fleet-small" } }))).is_ok());
}

#[test]
fn locations_and_scan_handle_malformed_and_edge_workflows() {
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
fn unresolved_jobs_respect_unanalyzable_policy_for_required_and_exact_label_jobs() {
    let root = crate::test_support::rule_fixture_root(RULE_ID).join("main");
    let files = vec![root.join(".github/workflows/ci.yml")];
    let sources = SourceStore::new(Arc::new(FileInventory::from_paths(&files)));
    for mode in ["advise", "ignore"] {
        let config: NoMistakesConfig = serde_yaml::from_str(&format!(
            r#"
rules:
  - rule: github-actions-runner-policy
    scope: repository
    options:
      unanalyzable: {mode}
      requiredJobs:
        "ci.yml:dynamic-runner": fleet-small
        dynamic-runner: fleet-small
        "ci.yml:absent-required": fleet-small
      exactLabelJobs:
        fleet-small:
          - ci.yml:dynamic-runner
          - ci.yml:extra-gpu
"#
        ))
        .unwrap();
        let diag =
            diagnostics_with_files_and_sources(&root, &config, &files, &sources, false).unwrap();
        assert!(
            diag.findings
                .iter()
                .all(|f| !(f.target.as_deref() == Some("dynamic-runner")
                    && (f.message.contains("was not found") || f.message.contains("expects")))),
            "unexpected blocking summary finding under {mode}: {:?}",
            diag.findings
        );
        assert!(diag.findings.iter().any(|f| {
            f.target.as_deref() == Some("absent-required") && f.message.contains("was not found")
        }));
        assert!(diag.findings.iter().any(|f| {
            f.target.as_deref() == Some("extra-gpu") && f.message.contains("exactLabelJobs expects")
        }));
        if mode == "advise" {
            assert!(
                diag.advisories
                    .iter()
                    .any(|a| a.target.as_deref() == Some("dynamic-runner")),
                "expected advisory for dynamic-runner job under advise"
            );
        } else {
            assert!(diag.advisories.is_empty());
            assert!(diag
                .findings
                .iter()
                .all(|f| f.target.as_deref() != Some("dynamic-runner")));
        }
    }
}

#[test]
fn array_runner_and_root_merge_respect_required_jobs_and_unanalyzable_policy() {
    let root = crate::test_support::rule_fixture_root(RULE_ID).join("main");
    let ci = vec![root.join(".github/workflows/ci.yml")];
    let sources = SourceStore::new(Arc::new(FileInventory::from_paths(&ci)));
    let arr_cfg: NoMistakesConfig = serde_yaml::from_str(
        "rules:\n  - rule: github-actions-runner-policy\n    scope: repository\n    options:\n      requiredJobs:\n        array-runner: fleet-small\n",
    )
    .unwrap();
    let arr_diag =
        diagnostics_with_files_and_sources(&root, &arr_cfg, &ci, &sources, false).unwrap();
    assert!(
        arr_diag
            .findings
            .iter()
            .any(|f| { f.target.as_deref() == Some("array-runner") && f.line == 21 }),
        "expected a finding on the array declaration: {:?}",
        arr_diag.findings
    );
    assert!(
        arr_diag
            .findings
            .iter()
            .all(|f| !f.message.contains("was not found")),
        "{:?}",
        arr_diag.findings
    );

    let rm_root = crate::test_support::rule_fixture_root(RULE_ID).join("root-merge");
    let rm_ci = vec![rm_root.join(".github/workflows/ci.yml")];
    let rm_src = SourceStore::new(Arc::new(FileInventory::from_paths(&rm_ci)));
    let rm_rep: NoMistakesConfig = serde_yaml::from_str(
        "rules:\n  - rule: github-actions-runner-policy\n    scope: repository\n    options:\n      unanalyzable: report\n      requiredJobs:\n        ci.yml:build: fleet-small\n",
    )
    .unwrap();
    let rm_rep_diag =
        diagnostics_with_files_and_sources(&rm_root, &rm_rep, &rm_ci, &rm_src, false).unwrap();
    assert_eq!(rm_rep_diag.findings.len(), 1, "{:?}", rm_rep_diag.findings);
    assert!(
        rm_rep_diag.findings[0].message.contains("YAML merge key"),
        "{:?}",
        rm_rep_diag.findings
    );
    let rm_ign: NoMistakesConfig = serde_yaml::from_str(
        "rules:\n  - rule: github-actions-runner-policy\n    scope: repository\n    options:\n      unanalyzable: ignore\n      requiredJobs:\n        ci.yml:build: fleet-small\n",
    )
    .unwrap();
    let rm_ign_diag =
        diagnostics_with_files_and_sources(&rm_root, &rm_ign, &rm_ci, &rm_src, false).unwrap();
    assert!(
        rm_ign_diag.findings.is_empty(),
        "{:?}",
        rm_ign_diag.findings
    );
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
