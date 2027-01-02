use crate::common::{
    classify_suppression, load_rule_config, parse_rule_config, rule_fixture_root, sort_findings,
    suppress_findings,
};
use no_mistakes_rule_kernel::file_diagnostics::{AnalysisDiagnostics, Unanalyzable};
use no_mistakes_rules_actions::runner_policy::{
    aggregate::aggregate_rule_application,
    options::{compile, CompiledOptions, Options},
    policy::RestrictedActionBudget,
    scan::{finding, scan_loaded_workflow, WorkflowScan},
    RULE_ID,
};
use no_mistakes_rules_actions::yaml_document::Document;
use std::collections::BTreeSet;
use std::path::Path;

pub(super) fn load_doc(
    rel: &str,
    path: &Path,
) -> Result<Document, Box<no_mistakes_rule_kernel::finding::RuleFinding>> {
    let source = std::fs::read_to_string(path).map_err(|err| {
        Box::new(finding(
            rel,
            1,
            "unanalyzable",
            format!("cannot read source ({err})"),
        ))
    })?;
    Document::parse_single_with_scalars(&source).map_err(|err| {
        Box::new(finding(
            rel,
            err.line(),
            "unanalyzable",
            "YAML could not be parsed as a single workflow document".into(),
        ))
    })
}

pub(super) fn scan_workflow(
    root: &Path,
    rel: &str,
    opts: &CompiledOptions,
    policy: Unanalyzable,
    budget: RestrictedActionBudget,
    message: Option<&str>,
) -> WorkflowScan {
    let loaded = load_doc(rel, &root.join(rel));
    let suppress = |item: &no_mistakes_rule_kernel::finding::RuleFinding, advisory: bool| {
        classify_suppression(root, item, advisory)
    };
    scan_loaded_workflow(
        rel,
        loaded.as_ref().map_err(|err| err.as_ref()),
        opts,
        policy,
        budget,
        message,
        Some(&suppress),
    )
}

pub(super) fn run_workflows(
    root: &Path,
    rels: &[&str],
    opts: &CompiledOptions,
    policy: Unanalyzable,
    message: Option<&str>,
    defer_suppression: bool,
) -> AnalysisDiagnostics {
    let scans = rels
        .iter()
        .map(|rel| {
            scan_workflow(
                root,
                rel,
                opts,
                policy,
                RestrictedActionBudget::default(),
                message,
            )
        })
        .collect();
    let empty = BTreeSet::new();
    let (mut diag, _) = aggregate_rule_application(scans, opts, &empty, &empty, message);
    if !defer_suppression {
        suppress_findings(root, &mut diag.findings);
        suppress_findings(root, &mut diag.advisories);
    }
    sort_findings(&mut diag.findings);
    sort_findings(&mut diag.advisories);
    diag
}

fn run_config(
    root: &Path,
    rels: &[&str],
    yaml: &str,
    defer_suppression: bool,
) -> AnalysisDiagnostics {
    let (raw, message, policy): (Options, _, _) = parse_rule_config(yaml, RULE_ID);
    let opts = compile(raw).unwrap();
    run_workflows(
        root,
        rels,
        &opts,
        policy,
        message.as_deref(),
        defer_suppression,
    )
}

fn scan_fixture(name: &str, config_file: &str) -> AnalysisDiagnostics {
    let root = rule_fixture_root(RULE_ID).join(name);
    let (raw, message, policy): (Options, _, _) =
        load_rule_config(&root.join(config_file), RULE_ID);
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
fn upstream_matrix_uncertainty_keeps_definite_policy_violations_under_advise() {
    let root = rule_fixture_root(RULE_ID).join("matrix");
    let diagnostics = run_config(
        &root,
        &[
            ".github/workflows/uncertain-exclude.yml",
            ".github/workflows/uncertain-include.yml",
        ],
        "rules:\n  - rule: github-actions-runner-policy\n    scope: repository\n    options: { allowedLabels: [fleet-small], unanalyzable: advise }\n",
        true,
    );
    assert_eq!(diagnostics.findings.len(), 2, "{:?}", diagnostics.findings);
    assert!(diagnostics
        .findings
        .iter()
        .any(|finding| finding.message.contains("fleet-large")));
    assert!(diagnostics
        .findings
        .iter()
        .any(|finding| finding.message.contains("fleet-medium")));
    assert_eq!(
        diagnostics.advisories.len(),
        2,
        "{:?}",
        diagnostics.advisories
    );
    assert!(diagnostics
        .advisories
        .iter()
        .any(|item| item.message.contains("`strategy.matrix.exclude`")));
    assert!(diagnostics
        .advisories
        .iter()
        .any(|item| item.message.contains("`strategy.matrix.include`")));
}

#[test]
fn runner_policy_keeps_definite_labels_when_matrix_analysis_is_incomplete() {
    let root = rule_fixture_root(RULE_ID).join("matrix-membership-review");
    let exclusion_cases = ["exclude-limit.yml", "exclude-limit-static.yml"];
    let rels = [
        ".github/workflows/exclude-limit.yml",
        ".github/workflows/exclude-limit-static.yml",
        ".github/workflows/dynamic-membership.yml",
    ];
    for mode in ["advise", "ignore"] {
        let yaml = format!(
            r#"
rules:
  - rule: github-actions-runner-policy
    scope: repository
    options:
      unanalyzable: {mode}
      allowedLabels: [fleet-allowed]
      requiredJobs:
        dynamic-membership.yml:dynamic: fleet-allowed
      exactLabelJobs:
        fleet-dynamic: []
      restrictedLabels:
        fleet-dynamic: {{ disallowServices: true }}
"#
        );
        let report = run_config(&root, &rels, &yaml, false);
        assert_eq!(report.findings.len(), 8, "{mode}: {:?}", report.findings);
        for file in exclusion_cases {
            assert!(
                report.findings.iter().any(|item| {
                    item.file.rsplit('/').next() == Some(file)
                        && item
                            .message
                            .contains("disallowed runner label `fleet-denied`")
                }),
                "{mode}: {file}"
            );
        }
        for target in ["verify-object", "verify-incompatible-suffix"] {
            assert!(
                report.findings.iter().any(|item| {
                    item.target.as_deref() == Some(target)
                        && item
                            .message
                            .contains("disallowed runner label `fleet-denied`")
                }),
                "{mode}: {:?}",
                report.findings
            );
        }
        assert!(report.findings.iter().any(|item| item
            .message
            .contains("disallowed runner label `fleet-dynamic`")));
        assert!(report
            .findings
            .iter()
            .any(|item| item.message.contains("must not declare `services`")));
        assert_eq!(report.advisories.len(), 5 * usize::from(mode == "advise"));
        if mode == "advise" {
            assert!(report
                .advisories
                .iter()
                .any(|item| item.message.contains("static comparison work limit")));
            assert!(report.advisories.iter().any(|item| {
                item.message.contains("not a static mapping")
                    && item.message.contains("${{ fromJSON(inputs.matrix) }}")
                    && item.message.contains("`requiredJobs`")
            }));
        }
    }
}

#[test]
fn dynamic_include_keeps_runners_anchored_in_original_axes() {
    let root = rule_fixture_root(RULE_ID).join("matrix-membership-review");
    let report = run_config(
        &root,
        &[".github/workflows/dynamic-include.yml"],
        r"
rules:
  - rule: github-actions-runner-policy
    scope: repository
    options:
      unanalyzable: advise
      allowedLabels: [fleet-allowed]
",
        false,
    );
    assert_eq!(report.findings.len(), 1, "{:?}", report.findings);
    assert!(report.findings[0]
        .message
        .contains("disallowed runner label `fleet-denied`"));
    assert_eq!(report.advisories.len(), 2);
    assert!(report
        .advisories
        .iter()
        .all(|item| item.message.contains("include")));
}

#[test]
fn unknown_literal_membership_checks_wrong_assignments_without_counting_jobs() {
    let root = rule_fixture_root(RULE_ID).join("matrix-membership-review");
    let rels = [".github/workflows/dynamic-assignment.yml"];
    for mode in ["advise", "ignore"] {
        let yaml = format!(
            r"
rules:
  - rule: github-actions-runner-policy
    scope: repository
    options:
      unanalyzable: {mode}
      requiredJobs:
        dynamic-assignment.yml:dynamic: fleet-allowed
        dynamic-assignment.yml:expected: fleet-dynamic
      exactLabelJobs:
        Fleet-Dynamic: [dynamic-assignment.yml:expected, dynamic-assignment.yml:mismatch]
"
        );
        let report = run_config(&root, &rels, &yaml, false);
        assert_eq!(report.findings.len(), 3, "{mode}: {:?}", report.findings);
        assert!(report
            .findings
            .iter()
            .any(|item| item.message.contains("must run on `fleet-allowed`")));
        assert!(report
            .findings
            .iter()
            .any(|item| item.message.contains("restricted by exactLabelJobs")));
        assert!(report.findings.iter().any(|item| item.message.contains(
            "exactLabelJobs expects `dynamic-assignment.yml:mismatch` to run on `Fleet-Dynamic`"
        )));
        assert_eq!(report.advisories.len(), 3 * usize::from(mode == "advise"));
    }
}

#[test]
fn dynamic_matrix_entry_keys_leave_runner_labels_unresolved() {
    let root = rule_fixture_root(RULE_ID).join("matrix-membership-review");
    let report = run_config(
        &root,
        &[".github/workflows/dynamic-entry-keys.yml"],
        r"
rules:
  - rule: github-actions-runner-policy
    scope: repository
    options:
      unanalyzable: advise
      allowedLabels: [fleet-allowed]
",
        false,
    );
    assert!(report.findings.is_empty());
    assert_eq!(report.advisories.len(), 2);
    for entry in ["include", "exclude"] {
        let expected = format!("`strategy.matrix.{entry}` uses a dynamic key");
        assert!(report
            .advisories
            .iter()
            .any(|item| item.message.contains(&expected)));
    }
}

#[test]
fn expression_keys_do_not_make_nested_exclusions_definitely_miss() {
    let root = rule_fixture_root(RULE_ID).join("matrix-membership-review");
    let rels = [".github/workflows/nested-exclude-expression-keys.yml"];
    for mode in ["advise", "ignore"] {
        let yaml = format!(
            r"
rules:
  - rule: github-actions-runner-policy
    scope: repository
    options:
      unanalyzable: {mode}
      allowedLabels: [fleet-allowed]
"
        );
        let report = run_config(&root, &rels, &yaml, false);
        assert_eq!(report.findings.len(), 1, "{mode}: {:?}", report.findings);
        assert_eq!(
            report.findings[0].target.as_deref(),
            Some("independent-mismatch")
        );
        assert_eq!(report.advisories.len(), 2 * usize::from(mode == "advise"));
        assert!(report
            .advisories
            .iter()
            .all(|finding| finding.message.contains("dynamic matrix key")));
    }
}

#[test]
fn quoted_scalar_keys_in_dynamic_exclusions_stay_uncertain_without_false_violation() {
    let root = rule_fixture_root(RULE_ID).join("matrix-membership-review");
    let rels = [".github/workflows/nested-exclude-quoted-keys.yml"];
    for mode in ["advise", "ignore"] {
        let yaml = format!(
            "rules:\n  - rule: github-actions-runner-policy\n    scope: repository\n    options:\n      unanalyzable: {mode}\n      allowedLabels: [fleet-allowed]\n"
        );
        let report = run_config(&root, &rels, &yaml, false);
        assert!(report.findings.is_empty(), "{mode}: {:?}", report.findings);
        assert_eq!(report.advisories.len(), usize::from(mode == "advise"));
    }
}

#[test]
fn scalar_matrix_restrictions_survive_a_suppressed_array_row() {
    let diagnostics = scan_fixture("mixed-array-suppressed", "config.yml");
    assert_eq!(diagnostics.findings.len(), 1, "{:?}", diagnostics.findings);
    let finding = &diagnostics.findings[0];
    assert_eq!(finding.line, 9);
    assert!(finding.message.contains("must not declare `services`"));
}

#[test]
fn mixed_matrix_arrays_remain_blocking_for_direct_and_wrapped_runs_on_under_ignore() {
    let diagnostics = scan_fixture("mixed-array-wrappers", "config.yml");
    let targets = |message: &str| {
        diagnostics
            .findings
            .iter()
            .filter(|finding| finding.message.contains(message))
            .map(|finding| finding.target.as_deref().unwrap())
            .collect::<Vec<_>>()
    };
    assert_eq!(targets("uses a `runs-on` array"), ["direct", "wrapped"]);
    let known_jobs = ["direct", "wrapped", "scalar-direct", "scalar-wrapped"];
    assert_eq!(targets("must not declare `services`"), known_jobs);
    assert_eq!(targets("disallowed runner label"), known_jobs);
}

#[test]
fn mapped_runner_labels_report_extra_field_uncertainty() {
    let diagnostics = scan_fixture("mixed-array-wrappers", "config-advise.yml");
    assert_eq!(diagnostics.advisories.len(), 1);
    assert_eq!(
        diagnostics.advisories[0].target.as_deref(),
        Some("scalar-wrapped")
    );
    assert!(diagnostics.advisories[0]
        .message
        .contains("`runs-on` uses a mapping"));
    assert!(diagnostics.findings.iter().any(|finding| {
        finding.target.as_deref() == Some("scalar-wrapped")
            && finding.message.contains("disallowed runner label")
    }));
}
