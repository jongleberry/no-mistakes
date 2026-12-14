use crate::common::{load_rule_config, parse_rule_config, rule_fixture_root, suppress_findings};
use crate::runner_policy_matrix::{run_workflows, scan_workflow};
use no_mistakes_rule_kernel::file_diagnostics::{AnalysisDiagnostics, Unanalyzable};
use no_mistakes_rules_actions::runner_policy::{
    locations::WorkflowLocations,
    options::{compile, Options, RestrictedLabelPolicy},
    policy::RestrictedActionBudget,
    RULE_ID,
};
use no_mistakes_rules_actions::yaml_document::Document;
use std::collections::BTreeMap;

fn run_single(fixture: &str, yaml: &str) -> AnalysisDiagnostics {
    let root = rule_fixture_root(RULE_ID).join(fixture);
    let (raw, message, policy): (Options, _, _) = parse_rule_config(yaml, RULE_ID);
    let opts = compile(raw).unwrap();
    run_workflows(
        &root,
        &[".github/workflows/ci.yml"],
        &opts,
        policy,
        message.as_deref(),
        false,
    )
}

#[test]
fn suppression_tracks_each_aliased_step_and_list_occurrence() {
    let root = rule_fixture_root(RULE_ID).join("aliases");
    let source = std::fs::read_to_string(root.join(".github/workflows/ci.yml")).unwrap();
    let doc = Document::parse_with_scalars(&source).unwrap();
    let locations = WorkflowLocations::from_document(&doc);
    assert!(locations.jobs_line > 1);
    let diag = run_single(
        "aliases",
        r#"
rules:
  - rule: github-actions-runner-policy
    scope: repository
    options:
      restrictedLabels:
        fleet:
          disallowedActionPrefixes: ["docker://"]
"#,
    );
    let lines: Vec<_> = diag.findings.iter().map(|finding| finding.line).collect();
    assert_eq!(lines, [8, 13, 21, 25], "{:?}", diag.findings);
}

#[test]
fn whole_job_alias_reports_and_suppresses_at_each_occurrence() {
    let diag = run_single(
        "job-aliases",
        r#"
rules:
  - rule: github-actions-runner-policy
    scope: repository
    options:
      allowedLabels: [fleet]
      restrictedLabels:
        fleet-old:
          disallowServices: true
          disallowedActionPrefixes: ["fixture-owner/"]
"#,
    );
    let lines: Vec<_> = diag.findings.iter().map(|finding| finding.line).collect();
    assert_eq!(lines, [9, 9, 9, 11, 12, 15], "{:?}", diag.findings);
}

#[test]
fn multiline_job_alias_findings_use_the_alias_line() {
    let diag = run_single(
        "job-alias-multiline",
        r#"
rules:
  - rule: github-actions-runner-policy
    scope: repository
    options:
      allowedLabels: [fleet]
      restrictedLabels:
        fleet-old:
          disallowServices: true
          disallowedActionPrefixes: ["fixture-owner/"]
"#,
    );
    let lines: Vec<_> = diag.findings.iter().map(|finding| finding.line).collect();
    assert_eq!(lines, [10, 10, 10], "{:?}", diag.findings);
}

#[test]
fn suppressed_audit_cap_does_not_hide_later_unicode_action_violation() {
    let root = rule_fixture_root(RULE_ID).join("action-budget");
    let names = ["audit-cap.yml", "audit-only.yml", "audit-file.yml"];
    let opts = compile(Options {
        restricted_labels: BTreeMap::from([(
            "fleet".into(),
            RestrictedLabelPolicy {
                disallow_services: false,
                disallowed_action_prefixes: vec![
                    "fixture-owner/".into(),
                    "./.github/actions/équipe".into(),
                ],
            },
        )]),
        ..Options::default()
    })
    .unwrap();
    for mode in [
        Unanalyzable::Report,
        Unanalyzable::Advise,
        Unanalyzable::Ignore,
    ] {
        for name in names {
            let rel = format!(".github/workflows/{name}");
            let scan = scan_workflow(
                &root,
                &rel,
                &opts,
                mode,
                RestrictedActionBudget::default(),
                None,
            );
            let expected = usize::from(name == "audit-cap.yml");
            assert_eq!(scan.diagnostics.findings.len(), expected, "{name} {mode:?}");
            assert!(scan.diagnostics.advisories.is_empty(), "{name} {mode:?}");
            let retained = if name == "audit-file.yml" { 128 } else { 130 };
            assert_eq!(
                scan.diagnostics.suppressed.len(),
                retained,
                "{name} {mode:?}"
            );
            assert!(scan.diagnostics.suppressed[128..]
                .iter()
                .all(|r| r.reason.contains("detail budget was exhausted")));
            if expected == 1 {
                assert_eq!(scan.diagnostics.findings[0].line, 136);
                assert!(scan.diagnostics.findings[0]
                    .message
                    .contains("./.github/actions/Équipe/run"));
            }
        }
    }
}

#[test]
fn action_prefix_case_matching_does_not_split_unicode_scalars() {
    let root = rule_fixture_root(RULE_ID).join("action-budget");
    let rel = ".github/workflows/unicode-prefix.yml";
    let opts = compile(Options {
        restricted_labels: BTreeMap::from([(
            "fleet".into(),
            RestrictedLabelPolicy {
                disallow_services: false,
                disallowed_action_prefixes: vec![
                    "./.github/actions/équipe".into(),
                    "./.github/actions/i".into(),
                ],
            },
        )]),
        ..Options::default()
    })
    .unwrap();
    let scan = scan_workflow(
        &root,
        rel,
        &opts,
        Unanalyzable::Report,
        RestrictedActionBudget::default(),
        None,
    );
    assert_eq!(
        scan.diagnostics.findings.len(),
        1,
        "{:?}",
        scan.diagnostics.findings
    );
    assert_eq!(scan.diagnostics.findings[0].line, 6);
    assert!(scan.diagnostics.findings[0].message.contains("Équipe"));
}

#[test]
fn oversized_custom_message_does_not_expand_compact_suppression_records() {
    let root = rule_fixture_root(RULE_ID).join("audit-end");
    let (raw, _, policy): (Options, _, _) = load_rule_config(&root.join("config.yml"), RULE_ID);
    let opts = compile(raw).unwrap();
    let oversized = "x".repeat(1_048_577);
    let report = run_workflows(
        &root,
        &[".github/workflows/ci.yml"],
        &opts,
        policy,
        Some(&oversized),
        true,
    );
    assert!(report.findings.is_empty(), "{:?}", report.findings);
    assert!(report.advisories.is_empty());
    assert_eq!(report.suppressed.len(), 130);
    assert!(report
        .suppressed
        .iter()
        .all(|record| record.reason.len() < 256));
}

#[test]
fn restricted_actions_match_raw_and_normalized_repository_references() {
    let root = rule_fixture_root(RULE_ID).join("action-budget");
    let rel = ".github/workflows/canonical-action-reference.yml";
    let opts = compile(Options {
        restricted_labels: BTreeMap::from([(
            "fleet".into(),
            RestrictedLabelPolicy {
                disallow_services: false,
                disallowed_action_prefixes: vec![
                    "fixture-owner/fixture-action/tools@01234567".into(),
                    "fixture-owner//fixture-action\\other".into(),
                ],
            },
        )]),
        ..Options::default()
    })
    .unwrap();
    let scan = scan_workflow(
        &root,
        rel,
        &opts,
        Unanalyzable::Report,
        RestrictedActionBudget::default(),
        None,
    );
    let lines: Vec<_> = scan
        .diagnostics
        .findings
        .iter()
        .map(|finding| finding.line)
        .collect();
    assert_eq!(lines, [5, 6, 7]);
}

#[test]
fn workflow_uses_unicode_runner_identity_for_restrictions_and_exact_membership() {
    let diagnostics = run_single(
        "label-identity",
        "rules:\n  - rule: github-actions-runner-policy\n    scope: repository\n    options:\n      allowedLabels: ['fléét-σ']\n      exactLabelJobs: {'fléét-σ': ['ci.yml:build']}\n      restrictedLabels: {'fléét-σ': {disallowServices: true}}\n",
    );
    assert_eq!(diagnostics.findings.len(), 2, "{:?}", diagnostics.findings);
    assert!(diagnostics
        .findings
        .iter()
        .any(|finding| finding.message.contains("disallowed runner label")));
    assert!(diagnostics
        .findings
        .iter()
        .any(|finding| finding.message.contains("must not declare `services`")));
    assert!(diagnostics.advisories.is_empty());
}

#[test]
fn restricted_action_budget_is_shared_across_aliased_jobs_and_preserves_findings() {
    let root = rule_fixture_root(RULE_ID).join("action-budget");
    let names = [
        "action-budget-step-suppression.yml",
        "action-budget-file-suppression.yml",
    ];
    let step_suppression_name = names[0];
    let opts = compile(Options {
        restricted_labels: BTreeMap::from([(
            "fleet".into(),
            RestrictedLabelPolicy {
                disallow_services: false,
                disallowed_action_prefixes: vec!["docker://".into()],
            },
        )]),
        ..Options::default()
    })
    .unwrap();

    for name in names {
        let rel = format!(".github/workflows/{name}");
        let scan = scan_workflow(
            &root,
            &rel,
            &opts,
            Unanalyzable::Report,
            RestrictedActionBudget::with_limits(usize::MAX, 1),
            None,
        );
        assert!(
            scan.unresolved_jobs.is_empty(),
            "known runner labels stay resolved: {name}"
        );
        let expected_actions = usize::from(name.contains("step-suppression"));
        let expected_overflow = usize::from(name.contains("step-suppression"));
        assert_eq!(
            scan.diagnostics
                .findings
                .iter()
                .filter(|f| f.line == 0 && f.target.as_deref() == Some("unanalyzable"))
                .count(),
            expected_overflow,
            "one workflow-scoped budget diagnostic: {name}"
        );
        assert_eq!(
            scan.diagnostics
                .findings
                .iter()
                .filter(|f| f.message.contains("uses disallowed action"))
                .count(),
            expected_actions,
            "findings before exhaustion are preserved: {name}"
        );
        assert_eq!(
            scan.diagnostics.suppressed.len(),
            2,
            "suppressed action records are retained: {name}"
        );
        let mut findings = scan.diagnostics.findings;
        suppress_findings(&root, &mut findings);
        if name.contains("step-suppression") {
            assert_eq!(findings.len(), 2);
            assert_eq!(findings.iter().filter(|f| f.line == 0).count(), 1);
        } else {
            assert!(findings.is_empty());
        }
    }

    let rel = format!(".github/workflows/{step_suppression_name}");
    for (policy, name) in [
        (Unanalyzable::Advise, "advise"),
        (Unanalyzable::Ignore, "ignore"),
    ] {
        let scan = scan_workflow(
            &root,
            &rel,
            &opts,
            policy,
            RestrictedActionBudget::with_limits(usize::MAX, 1),
            None,
        );
        assert_eq!(
            scan.diagnostics
                .findings
                .iter()
                .filter(|f| f.line == 0)
                .count(),
            1,
            "{name}"
        );
        assert!(scan.diagnostics.advisories.is_empty());
        assert!(scan.unresolved_jobs.is_empty());
        let mut findings = scan.diagnostics.findings;
        suppress_findings(&root, &mut findings);
        assert_eq!(findings.iter().filter(|f| f.line == 0).count(), 1, "{name}");
        assert_eq!(findings.len(), 2, "{name}");
    }
}

fn report_with_configured_message(
    fixture: &str,
    workflow: &str,
    message_bytes: usize,
) -> AnalysisDiagnostics {
    let fixtures = rule_fixture_root(RULE_ID);
    let (raw, _, policy): (Options, _, _) =
        load_rule_config(&fixtures.join("control-text/config.yml"), RULE_ID);
    let opts = compile(raw).unwrap();
    let message = "x".repeat(message_bytes);
    let rel = format!(".github/workflows/{workflow}");
    run_workflows(
        &fixtures.join(fixture),
        &[&rel],
        &opts,
        policy,
        Some(&message),
        false,
    )
}

#[test]
fn suppressed_diagnostic_leaves_budget_for_visible_finding() {
    let report = report_with_configured_message("diagnostic-budget", "ci.yml", 600 * 1024);
    assert_eq!(report.findings.len(), 1);
    assert_eq!(report.findings[0].line, 5);
    assert_eq!(report.findings[0].target.as_deref(), Some("visible"));
    assert_eq!(report.suppressed.len(), 1);
    assert_eq!(report.suppressed[0].line, Some(3));
}

#[test]
fn oversized_configured_message_keeps_the_overflow_marker_bounded() {
    for (fixture, workflow) in [
        ("control-text", "ci.yml"),
        ("scan-edges", "broken.yml"),
        ("scan-edges", "sequence.yml"),
        ("scan-edges", "missing-jobs.yml"),
        ("scan-edges", "scalar-jobs.yml"),
    ] {
        let report = report_with_configured_message(fixture, workflow, 1024 * 1024 + 1);
        assert_eq!(report.findings.len(), 1, "{workflow}");
        let finding = &report.findings[0];
        assert_eq!(finding.line, 0, "{workflow}");
        assert!(
            finding.message.contains("workflow diagnostic size limit"),
            "{workflow}"
        );
        assert!(finding.message.len() < 256, "{workflow}");
    }
}
