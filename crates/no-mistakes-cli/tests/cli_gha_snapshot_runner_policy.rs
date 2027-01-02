use super::check_json_snapshot::{assert_saved_fixture, rules_path};

const RULE: &str = "github-actions-runner-policy";

#[test]
fn runner_policy_check_json_snapshot() {
    let root = rules_path(RULE, "fixture", "main");
    assert_saved_fixture(
        "github_actions_runner_policy",
        &[
            (
                "report",
                root.clone(),
                rules_path(RULE, "configs", "default.yml"),
            ),
            ("advise", root, rules_path(RULE, "configs", "advise.yml")),
            (
                "matrix_merge_advisory",
                rules_path(RULE, "fixture", "matrix-merge"),
                rules_path(RULE, "configs", "matrix-merge.yml"),
            ),
            (
                "partial_matrix_exclusion",
                rules_path(RULE, "fixture", "matrix"),
                rules_path(RULE, "configs", "matrix-merge.yml"),
            ),
            (
                "workflow_shape_advisories",
                rules_path(RULE, "fixture", "scan-edges"),
                rules_path(RULE, "configs", "workflow-shapes.yml"),
            ),
            (
                "workflow_matrix_scalars",
                rules_path(RULE, "fixture", "matrix-scalars"),
                rules_path(RULE, "configs", "matrix-scalars.yml"),
            ),
            (
                "fully_excluded_required_job",
                rules_path(RULE, "fixture", "matrix-required"),
                rules_path(RULE, "configs", "matrix-required.yml"),
            ),
        ],
    );
}

#[test]
fn merge_uncertainty_preserves_confirmed_action_quota() {
    let root = rules_path(RULE, "fixture", "merge-action-budget");
    assert_saved_fixture(
        "github_actions_runner_policy_merge_action_budget",
        &[("ignore", root.clone(), root.join("config.yml"))],
    );
}

#[test]
fn directive_audit_retains_uses_after_suppression_detail_cap() {
    let root = rules_path(RULE, "fixture", "audit-end");
    for config in ["config.yml", "config-byte.yml"] {
        let output = std::process::Command::new(env!("CARGO_BIN_EXE_no-mistakes"))
            .args([
                "check",
                "--format",
                "json",
                "--include-suppressed",
                "--root",
            ])
            .arg(&root)
            .arg("--config")
            .arg(root.join(config))
            .output()
            .unwrap();
        let report: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
        assert!(output.status.success(), "{config} {report}");
        assert!(
            report["rules"].as_array().unwrap().is_empty(),
            "{config} {report}"
        );
        let suppressed = report["suppressed"].as_array().unwrap();
        assert_eq!(suppressed.len(), 130, "{config}");
        let compact = suppressed
            .iter()
            .filter(|item| {
                item["reason"]
                    .as_str()
                    .unwrap()
                    .contains("detail budget was exhausted")
            })
            .count();
        if config == "config.yml" {
            assert_eq!(compact, 2);
        } else {
            assert!(compact > 2, "{compact}");
        }
    }
}

#[test]
fn directive_audit_continues_after_the_active_action_finding_cap() {
    let root = rules_path(RULE, "fixture", "audit-after-action-cap");
    let output = std::process::Command::new(env!("CARGO_BIN_EXE_no-mistakes"))
        .args([
            "check",
            "--format",
            "json",
            "--include-suppressed",
            "--root",
        ])
        .arg(&root)
        .arg("--config")
        .arg(root.join("config.yml"))
        .output()
        .unwrap();
    let report: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(output.status.code(), Some(1), "{report}");
    let findings = report["rules"].as_array().unwrap();
    assert_eq!(findings.len(), 129, "{report}");
    assert!(
        findings.iter().all(|finding| finding["rule"] == RULE),
        "{report}"
    );
    assert_eq!(
        findings
            .iter()
            .filter(|finding| finding["line"] == 0)
            .count(),
        1
    );
    let suppressed = report["suppressed"].as_array().unwrap();
    assert_eq!(suppressed.len(), 1, "{report}");
    assert_eq!(suppressed[0]["line"], 135);
}

#[cfg(unix)]
#[test]
fn permissions_suppression_remains_active_without_runner_policy() {
    let root = rules_path(RULE, "fixture", "legacy-suppression/root");
    let output = std::process::Command::new(env!("CARGO_BIN_EXE_no-mistakes"))
        .args(["check", "--root"])
        .arg(&root)
        .arg("--config")
        .arg(root.join(".no-mistakes.yml"))
        .args(["--include-suppressed", "--format", "json"])
        .output()
        .unwrap();
    let report: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(output.status.code(), Some(0), "{report}");
    assert!(report["rules"].as_array().unwrap().is_empty(), "{report}");
    let suppressed = report["suppressed"].as_array().unwrap();
    assert_eq!(suppressed.len(), 1, "{report}");
    assert_eq!(suppressed[0]["rule"], "github-actions-job-permissions");
    assert_eq!(suppressed[0]["file"], ".github/workflows/legacy.yml");
    assert_eq!(suppressed[0]["directive"]["kind"], "file");
    assert_eq!(suppressed[0]["directive"]["line"], 1);
}

#[cfg(unix)]
#[test]
fn runner_policy_containment_unmasks_job_permissions_and_skips_outside_audit() {
    let root = rules_path(RULE, "fixture", "legacy-suppression/root");
    let config = rules_path(RULE, "fixture", "legacy-suppression/with-runner-policy.yml");
    let output = std::process::Command::new(env!("CARGO_BIN_EXE_no-mistakes"))
        .args(["check", "--root"])
        .arg(&root)
        .arg("--config")
        .arg(&config)
        .args(["--include-suppressed", "--format", "json"])
        .output()
        .unwrap();
    let report: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(output.status.code(), Some(1), "{report}");
    assert!(
        report["suppressed"].as_array().unwrap().is_empty(),
        "{report}"
    );
    let rules = report["rules"].as_array().unwrap();
    assert_eq!(rules.len(), 1, "{report}");
    assert_eq!(rules[0]["rule"], "github-actions-job-permissions");
    assert_eq!(rules[0]["file"], ".github/workflows/legacy.yml");
    assert_eq!(rules[0]["line"], 2);
    assert_eq!(rules[0]["target"], "workflow");
    assert!(
        report["advisories"].as_array().unwrap().is_empty(),
        "{report}"
    );
}

#[test]
fn excluded_scope_selectors_match_with_excluded_workflow_present_and_absent() {
    assert_saved_fixture(
        "github_actions_runner_policy_excluded_scope",
        &[
            (
                "present_exclude",
                rules_path(RULE, "fixture", "excluded-scope-present"),
                rules_path(RULE, "configs", "excluded-scope.yml"),
            ),
            (
                "absent_exclude",
                rules_path(RULE, "fixture", "excluded-scope-absent"),
                rules_path(RULE, "configs", "excluded-scope.yml"),
            ),
            (
                "present_include",
                rules_path(RULE, "fixture", "excluded-scope-present"),
                rules_path(RULE, "configs", "excluded-scope-include.yml"),
            ),
            (
                "absent_include",
                rules_path(RULE, "fixture", "excluded-scope-absent"),
                rules_path(RULE, "configs", "excluded-scope-include.yml"),
            ),
        ],
    );
}

#[test]
fn uncertain_matrix_retention_check_json_snapshot() {
    let root = rules_path(RULE, "fixture", "uncertain-matrix-retention");
    let bare = rules_path(RULE, "fixture", "bare-required-empty-matrix");
    assert_saved_fixture(
        "github_actions_runner_policy_uncertain_matrix_retention",
        &[
            (
                "report",
                root.clone(),
                rules_path(RULE, "configs", "uncertain-matrix-report.yml"),
            ),
            (
                "advise",
                root.clone(),
                rules_path(RULE, "configs", "uncertain-matrix-advise.yml"),
            ),
            (
                "ignore",
                root,
                rules_path(RULE, "configs", "uncertain-matrix-ignore.yml"),
            ),
            (
                "bare_required_empty_matrix",
                bare.clone(),
                bare.join("config.yml"),
            ),
        ],
    );
}

#[test]
fn low_effort_dispatch_preserves_runner_suppression_records() {
    let root = rules_path(RULE, "fixture", "low-effort-suppressions");
    for config in ["config-finite-sets.yml", "config-payload-compat.yml"] {
        let output = std::process::Command::new(env!("CARGO_BIN_EXE_no-mistakes"))
            .args([
                "check",
                "--format",
                "json",
                "--include-suppressed",
                "--root",
            ])
            .arg(&root)
            .arg("--config")
            .arg(root.join(config))
            .output()
            .unwrap();
        let report: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
        assert_eq!(output.status.code(), Some(0), "{config} {report}");
        assert!(
            report["rules"].as_array().unwrap().is_empty(),
            "{config} {report}"
        );
        let suppressed = report["suppressed"].as_array().unwrap();
        assert_eq!(suppressed.len(), 1, "{config} {report}");
        assert_eq!(suppressed[0]["rule"], RULE);
        assert_eq!(suppressed[0]["line"], 6);
    }
}

#[cfg(unix)]
#[test]
fn partial_dispatch_preserves_reusable_workflow_containment() {
    let root = rules_path(RULE, "fixture", "partial-dispatch-containment/repo");
    let run = |config: &str| {
        let output = std::process::Command::new(env!("CARGO_BIN_EXE_no-mistakes"))
            .args(["--jobs", "1", "check", "--format", "json", "--root"])
            .arg(&root)
            .arg("--config")
            .arg(root.join(config))
            .output()
            .unwrap();
        let report: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
        assert_eq!(output.status.code(), Some(1), "{config} {report}");
        report
    };
    let normal = run("config-normal.yml");
    let partial = run("config.yml");
    assert!(
        partial["incomplete"]
            .as_array()
            .is_some_and(|items| !items.is_empty()),
        "{partial}"
    );
    assert_eq!(partial["rules"], normal["rules"]);
}

#[test]
fn literal_runner_with_dynamic_matrix() {
    let root = rules_path(RULE, "fixture", "literal-matrix");
    let cases = ["literal", "literal-denied", "literal-required"].map(|name| {
        (
            name,
            root.clone(),
            rules_path(RULE, "configs", &format!("{name}.yml")),
        )
    });
    assert_saved_fixture("github_actions_runner_policy_literal", &cases);
}

#[test]
fn static_check_proofs_preserve_unresolved_inputs() {
    let root = rules_path("static-check-proofs", "", "");
    assert_saved_fixture(
        "static_check_proofs",
        &[("proofs", root.clone(), root.join(".no-mistakes.yml"))],
    );
}

#[test]
fn proof_cases_fixed_matrix_details() {
    let root = rules_path(RULE, "fixture", "fixed-matrix-details");
    assert_saved_fixture(
        "runner_fixed_matrix_details",
        &[("details", root.clone(), root.join(".no-mistakes.yml"))],
    );
}

#[test]
fn proof_cases_runner_shards() {
    let root = rules_path(RULE, "fixture", "shards");
    assert_saved_fixture(
        "runner_shards",
        &[("shards", root.clone(), root.join(".no-mistakes.yml"))],
    );
}
