use crate::common::{parse_rule_config, rule_fixture_root};
use crate::runner_policy_matrix::{run_workflows, scan_workflow};
use no_mistakes_rule_kernel::file_diagnostics::Unanalyzable;
use no_mistakes_rules_actions::runner_policy::{
    options::{compile, validate_options, Options, RestrictedLabelPolicy},
    policy::RestrictedActionBudget,
    RULE_ID,
};
use std::collections::BTreeMap;

#[test]
fn options_validation_rejects_empty_blank_malformed_and_unknown_inputs() {
    assert!(validate_options(&Options::default()).is_ok());
    let valid: Options = serde_yaml::from_str(
        r#"
allowedLabels: ["fleet-small"]
requiredJobs:
  ".github/workflows/ci.yml:build": "fleet-small"
  deploy: "fleet-small"
exactLabelJobs:
  "fleet-small": [".github/workflows/ci.yml:build", "nightly.yml:eval"]
restrictedLabels:
  "fleet-small":
    disallowServices: true
    disallowedActionPrefixes: ["docker://"]
excludePaths: [".github/workflows/excluded.yml"]
"#,
    )
    .unwrap();
    assert!(validate_options(&valid).is_ok());

    for invalid in [
        r#"allowedLabels: []"#,
        r#"allowedLabels: ["  "]"#,
        r#"requiredJobs: { " ": "fleet-small" }"#,
        r#"requiredJobs: { "ci.yml:": "fleet-small" }"#,
        r#"requiredJobs: { build: " " }"#,
        r#"exactLabelJobs: { " ": ["ci.yml:build"] }"#,
        r#"exactLabelJobs: { "fleet-small": ["build"] }"#,
        r#"exactLabelJobs: { "fleet-small": ["sub/ci.yml:build"] }"#,
        r#"restrictedLabels: { " ": { disallowServices: true } }"#,
        r#"restrictedLabels: { "fleet-small": { disallowedActionPrefixes: [" "] } }"#,
        r#"excludePaths: ["[unclosed"]"#,
    ] {
        let opts: Options = serde_yaml::from_str(invalid).unwrap();
        assert!(validate_options(&opts).is_err(), "{invalid}");
    }
    assert!(serde_yaml::from_str::<Options>("unknownField: true").is_err());
}

#[test]
fn malformed_workflow_shapes_keep_reliable_job_locations() {
    let root = rule_fixture_root(RULE_ID).join("scan-edges");
    let options = compile(Options {
        allowed_labels: Some(vec!["fleet-allowed".into()]),
        ..Options::default()
    })
    .unwrap();
    let scan = |file: &str, policy| {
        let rel = format!(".github/workflows/{file}");
        scan_workflow(
            &root,
            &rel,
            &options,
            policy,
            RestrictedActionBudget::default(),
            None,
        )
    };

    for file in ["invalid-file.yml", "broken.yml", "sequence.yml"] {
        let result = scan(file, Unanalyzable::Advise);
        assert!(result.unresolved_workflow, "{file}");
        assert_eq!(result.diagnostics.advisories.len(), 1, "{file}");
        assert!(result.diagnostics.findings.is_empty(), "{file}");
    }
    for (file, line) in [("scalar-jobs.yml", 2), ("multi-document.yml", 3)] {
        let result = scan(file, Unanalyzable::Report);
        assert!(result.unresolved_workflow, "{file}");
        assert_eq!(result.diagnostics.findings.len(), 1, "{file}");
        assert_eq!(result.diagnostics.findings[0].line, line, "{file}");
    }
    let no_jobs = scan("missing-jobs.yml", Unanalyzable::Report);
    assert!(no_jobs.unresolved_workflow);
    assert_eq!(no_jobs.diagnostics.findings.len(), 1);
    assert!(no_jobs.diagnostics.findings[0]
        .message
        .contains("does not declare `jobs`"));

    let mixed = scan("mixed.yml", Unanalyzable::Advise);
    assert!(mixed.unresolved_workflow);
    assert_eq!(mixed.unresolved_jobs.len(), 3);
    let lines: Vec<_> = mixed
        .diagnostics
        .advisories
        .iter()
        .map(|item| item.line)
        .collect();
    assert_eq!(lines, [1, 4, 5, 7], "{:?}", mixed.diagnostics.advisories);
    assert_eq!(mixed.diagnostics.findings.len(), 1);
    assert_eq!(mixed.diagnostics.findings[0].line, 9);
    assert!(mixed.diagnostics.findings[0]
        .message
        .contains("fleet-denied"));
    assert_eq!(
        mixed.diagnostics.findings[0].target.as_deref(),
        Some("valid")
    );
}

#[test]
fn ambiguous_jobs_and_invalid_calls_follow_unanalyzable_policy() {
    let root = rule_fixture_root(RULE_ID).join("scan-edges");
    let cases = [
        ("duplicate-jobs.yml", vec![5], None),
        (
            "malformed-job-keys.yml",
            vec![3, 5, 7, 13, 15, 19, 21, 23, 25, 27, 29, 31, 35, 39],
            Some(18),
        ),
        ("unrelated-alias.yml", vec![31], Some(33)),
    ];
    let opts = compile(Options {
        allowed_labels: Some(vec!["fleet-allowed".into()]),
        ..Options::default()
    })
    .unwrap();
    for (name, advisories, denied_at) in cases {
        let rel = format!(".github/workflows/{name}");
        let result = scan_workflow(
            &root,
            &rel,
            &opts,
            Unanalyzable::Advise,
            RestrictedActionBudget::default(),
            None,
        );
        assert_eq!(
            result
                .diagnostics
                .advisories
                .iter()
                .map(|finding| finding.line)
                .collect::<Vec<_>>(),
            advisories,
            "{name}"
        );
        assert_eq!(
            result
                .diagnostics
                .findings
                .iter()
                .map(|finding| finding.line)
                .collect::<Vec<_>>(),
            denied_at.into_iter().collect::<Vec<_>>(),
            "{name}"
        );
    }
}

#[test]
fn matrix_projection_limit_keeps_literal_restrictions_without_guessing_membership() {
    let root = rule_fixture_root(RULE_ID).join("projection-limit");
    let rel = ".github/workflows/ci.yml";
    let options = compile(Options {
        allowed_labels: Some(vec!["fleet-allowed".into()]),
        required_jobs: BTreeMap::from([("ci.yml:oversized".into(), "fleet-allowed".into())]),
        exact_label_jobs: BTreeMap::from([("fleet-denied".into(), vec!["ci.yml:ample".into()])]),
        restricted_labels: BTreeMap::from([(
            "fleet-denied".into(),
            RestrictedLabelPolicy {
                disallow_services: true,
                ..RestrictedLabelPolicy::default()
            },
        )]),
        ..Options::default()
    })
    .unwrap();
    for mode in [Unanalyzable::Advise, Unanalyzable::Ignore] {
        let result = scan_workflow(
            &root,
            rel,
            &options,
            mode,
            RestrictedActionBudget::default(),
            None,
        );
        assert!(!result.unresolved_workflow);
        assert_eq!(result.unresolved_jobs.len(), 1);
        assert_eq!(result.unresolved_jobs.first().unwrap().job, "oversized");
        assert!(result.matched_required.is_empty());
        assert!(result.label_jobs.is_empty());
        let findings = &result.diagnostics.findings;
        assert_eq!(findings.len(), 4, "{findings:?}");
        assert!(findings
            .iter()
            .all(|finding| finding.target.as_deref() == Some("oversized")));
        assert!(findings.iter().any(
            |finding| finding.message.contains("disallowed runner label")
                && finding.message.contains("fleet-denied")
        ));
        assert!(findings
            .iter()
            .any(|finding| finding.message.contains("services")));
        assert!(findings
            .iter()
            .any(|finding| finding.message.contains("must run on `fleet-allowed`")));
        assert!(findings
            .iter()
            .any(|finding| finding.message.contains("restricted by exactLabelJobs")));
        let advisories = &result.diagnostics.advisories;
        assert_eq!(
            advisories.len(),
            usize::from(matches!(mode, Unanalyzable::Advise))
        );
        if let Some(advisory) = advisories.first() {
            assert!(
                advisory.message.contains("strategy.matrix")
                    && advisory.message.contains("projection limit")
            );
        }
    }
}

#[test]
fn suppressed_exhaustion_report_does_not_block_dropped_known_action() {
    let root = rule_fixture_root(RULE_ID).join("projection-limit");
    let rel = ".github/workflows/ci.yml";
    let options = compile(Options::default()).unwrap();
    let mut scan = scan_workflow(
        &root,
        rel,
        &options,
        Unanalyzable::Ignore,
        RestrictedActionBudget::default(),
        None,
    );
    scan.restricted_action_budget.exhaust();
    scan.report_restricted_action_budget(rel, Unanalyzable::Ignore);
    assert!(scan.diagnostics.findings.is_empty());

    scan.restricted_action_budget.drop_known_action();
    scan.report_restricted_action_budget(rel, Unanalyzable::Ignore);
    scan.report_restricted_action_budget(rel, Unanalyzable::Ignore);
    assert_eq!(scan.diagnostics.findings.len(), 1);
    assert!(scan.diagnostics.findings[0].message.contains("omitted"));
}

#[test]
fn unresolved_jobs_respect_unanalyzable_policy_for_required_and_exact_label_jobs() {
    let root = rule_fixture_root(RULE_ID).join("main");
    for mode in ["advise", "ignore"] {
        let yaml = format!(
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
        );
        let (raw, message, policy): (Options, _, _) = parse_rule_config(&yaml, RULE_ID);
        let opts = compile(raw).unwrap();
        let diag = run_workflows(
            &root,
            &[".github/workflows/ci.yml"],
            &opts,
            policy,
            message.as_deref(),
            false,
        );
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
    let root = rule_fixture_root(RULE_ID).join("main");
    let (raw, message, policy): (Options, _, _) = parse_rule_config(
        "rules:\n  - rule: github-actions-runner-policy\n    scope: repository\n    options:\n      requiredJobs:\n        array-runner: fleet-small\n",
        RULE_ID,
    );
    let opts = compile(raw).unwrap();
    let arr_diag = run_workflows(
        &root,
        &[".github/workflows/ci.yml"],
        &opts,
        policy,
        message.as_deref(),
        false,
    );
    assert!(
        arr_diag
            .findings
            .iter()
            .any(|f| f.target.as_deref() == Some("array-runner") && f.line == 21),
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

    let rm_root = rule_fixture_root(RULE_ID).join("root-merge");
    let (raw, message, policy): (Options, _, _) = parse_rule_config(
        "rules:\n  - rule: github-actions-runner-policy\n    scope: repository\n    options:\n      unanalyzable: report\n      requiredJobs:\n        ci.yml:build: fleet-small\n",
        RULE_ID,
    );
    let opts = compile(raw).unwrap();
    let rm_rep_diag = run_workflows(
        &rm_root,
        &[".github/workflows/ci.yml"],
        &opts,
        policy,
        message.as_deref(),
        false,
    );
    assert_eq!(rm_rep_diag.findings.len(), 1, "{:?}", rm_rep_diag.findings);
    assert!(
        rm_rep_diag.findings[0].message.contains("YAML merge key"),
        "{:?}",
        rm_rep_diag.findings
    );

    let (raw, message, policy): (Options, _, _) = parse_rule_config(
        "rules:\n  - rule: github-actions-runner-policy\n    scope: repository\n    options:\n      unanalyzable: ignore\n      requiredJobs:\n        ci.yml:build: fleet-small\n",
        RULE_ID,
    );
    let opts = compile(raw).unwrap();
    let rm_ign_diag = run_workflows(
        &rm_root,
        &[".github/workflows/ci.yml"],
        &opts,
        policy,
        message.as_deref(),
        false,
    );
    assert!(
        rm_ign_diag.findings.is_empty(),
        "{:?}",
        rm_ign_diag.findings
    );
}
