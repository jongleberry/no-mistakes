use super::super::locations::WorkflowLocations;
use super::super::options::{compile, Options, RestrictedLabelPolicy, WorkflowJob};
use super::super::scan::WorkflowScan;
use super::{
    check_allowed_labels, check_required_jobs, check_restricted_labels, RestrictedActionBudget,
    RestrictedJobCtx,
};
use crate::codebase::yaml_document::Document;
use crate::config::v2::Unanalyzable;
use no_mistakes_rule_kernel::file_diagnostics::AnalysisDiagnostics;
use std::collections::{BTreeMap, BTreeSet};

fn job(workflow: &str, name: &str) -> WorkflowJob {
    WorkflowJob {
        workflow: workflow.into(),
        job: name.into(),
    }
}

#[test]
fn restricted_services_and_action_prefixes_respect_empty_and_case_boundaries() {
    let opts = compile(Options {
        restricted_labels: BTreeMap::from([(
            "fleet".into(),
            RestrictedLabelPolicy {
                disallow_services: true,
                disallowed_action_prefixes: vec!["DOCKER://".into()],
            },
        )]),
        ..Options::default()
    })
    .unwrap();
    let locations = WorkflowLocations::collect("");
    let path = crate::test_support::rule_fixture_root(super::super::RULE_ID)
        .join("services/boundaries.yml");
    let doc = Document::parse_with_scalars(&std::fs::read_to_string(path).unwrap()).unwrap();
    for (name, expected) in [
        ("absent", 0),
        ("null", 1),
        ("empty", 1),
        ("with_action", 2),
        ("invalid", 1),
    ] {
        let job = doc.field(doc.roots()[0], name).unwrap();
        let ctx = RestrictedJobCtx {
            rel: ".github/workflows/ci.yml",
            job_id: "build",
            doc: &doc,
            job,
            locations: &locations,
            unanalyzable: Unanalyzable::Report,
        };
        let mut diag = AnalysisDiagnostics::default();
        check_restricted_labels(
            &ctx,
            &BTreeSet::from(["FLEET".into(), "fleet".into()]),
            &opts,
            &mut diag,
        );
        assert_eq!(diag.findings.len(), expected, "{name}");
    }
}

#[test]
fn required_and_allowed_labels_report_only_actual_mismatches() {
    let opts = compile(Options {
        allowed_labels: Some(vec!["fleet".into()]),
        required_jobs: BTreeMap::from([("build".into(), "fleet".into())]),
        ..Options::default()
    })
    .unwrap();
    let mut out = WorkflowScan {
        workflow: "ci.yml".into(),
        jobs_line: 1,
        job_lines: BTreeMap::new(),
        label_jobs: Vec::new(),
        matched_required: BTreeSet::new(),
        unresolved_workflow: false,
        unresolved_jobs: BTreeSet::new(),
        fixed_unresolved_labels: BTreeMap::new(),
        restricted_action_budget: Default::default(),
        diagnostics: AnalysisDiagnostics::default(),
    };
    let labels = BTreeSet::from(["fleet".into(), "other".into()]);
    check_allowed_labels("ci.yml", "build", 7, &labels, &opts, &mut out.diagnostics);
    check_required_jobs(
        "ci.yml",
        &job("ci.yml", "build"),
        7,
        &labels,
        &opts,
        &mut out,
        true,
    );
    assert_eq!(out.diagnostics.findings.len(), 2);
    assert!(out
        .diagnostics
        .findings
        .iter()
        .any(|f| f.message.contains("disallowed runner label `other`")));
    assert!(out
        .diagnostics
        .findings
        .iter()
        .any(|f| f.message.contains("must run on `fleet`")));
    assert_eq!(out.matched_required.len(), 1);
}

#[test]
fn service_only_policy_reports_declarations_without_checking_actions() {
    let opts = compile(Options {
        restricted_labels: BTreeMap::from([(
            "fleet".into(),
            RestrictedLabelPolicy {
                disallow_services: true,
                disallowed_action_prefixes: Vec::new(),
            },
        )]),
        ..Options::default()
    })
    .unwrap();
    let path = crate::test_support::rule_fixture_root(super::super::RULE_ID)
        .join("services/boundaries.yml");
    let doc = Document::parse_with_scalars(&std::fs::read_to_string(path).unwrap()).unwrap();
    let locations = WorkflowLocations::collect("");
    for (name, expected) in [("absent", 0), ("empty", 1), ("with_action", 1)] {
        let ctx = RestrictedJobCtx {
            rel: ".github/workflows/ci.yml",
            job_id: "build",
            doc: &doc,
            job: doc.field(doc.roots()[0], name).unwrap(),
            locations: &locations,
            unanalyzable: Unanalyzable::Report,
        };
        let mut diagnostics = AnalysisDiagnostics::default();
        check_restricted_labels(
            &ctx,
            &BTreeSet::from(["fleet".into()]),
            &opts,
            &mut diagnostics,
        );
        assert_eq!(diagnostics.findings.len(), expected, "{name}");
        assert!(diagnostics
            .findings
            .iter()
            .all(|f| f.message.contains("services")));
    }
}

#[test]
fn restricted_action_prefixes_match_case_and_ignore_nonmatching_values() {
    let opts = compile(Options {
        restricted_labels: BTreeMap::from([(
            "fleet".into(),
            RestrictedLabelPolicy {
                disallow_services: false,
                disallowed_action_prefixes: vec!["DoCkEr://".into(), "é/".into()],
            },
        )]),
        ..Options::default()
    })
    .unwrap();
    let path =
        crate::test_support::rule_fixture_root(super::super::RULE_ID).join("services/actions.yml");
    let doc = Document::parse_with_scalars(&std::fs::read_to_string(path).unwrap()).unwrap();
    let locations = WorkflowLocations::collect("");
    for (name, expected) in [
        ("mixed_case", 2),
        ("unicode", 1),
        ("long_unicode", 1),
        ("no_steps", 0),
    ] {
        let ctx = RestrictedJobCtx {
            rel: ".github/workflows/ci.yml",
            job_id: "build",
            doc: &doc,
            job: doc.field(doc.roots()[0], name).unwrap(),
            locations: &locations,
            unanalyzable: Unanalyzable::Report,
        };
        let mut diagnostics = AnalysisDiagnostics::default();
        check_restricted_labels(
            &ctx,
            &BTreeSet::from(["FLEET".into(), "fleet".into()]),
            &opts,
            &mut diagnostics,
        );
        assert_eq!(diagnostics.findings.len(), expected, "{name}");
        assert!(diagnostics
            .findings
            .iter()
            .all(|f| f.message.contains("uses disallowed action")));
        if name == "long_unicode" {
            let shown = format!("docker://{}…", "€".repeat(81));
            assert!(diagnostics.findings[0].message.contains(&shown));
            assert!(!diagnostics.findings[0].message.contains("@v1"));
        }
    }
}

#[test]
fn restricted_action_budget_is_shared_across_aliased_jobs_and_preserves_findings() {
    use crate::codebase::rules::github_actions_runner_policy::scan::scan_workflow_with_budget;
    use crate::codebase::ts_source::{FileInventory, SourceStore};
    use std::sync::Arc;

    let root = crate::test_support::rule_fixture_root(super::super::RULE_ID).join("action-budget");
    let names = [
        "action-budget-step-suppression.yml",
        "action-budget-file-suppression.yml",
    ];
    let step_suppression_name = names[0];
    let paths = names.map(|name| root.join(".github/workflows").join(name));
    let sources = SourceStore::new(Arc::new(FileInventory::from_paths(&paths)));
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
        let scan = scan_workflow_with_budget(
            &root,
            &root.join(&rel),
            &rel,
            &sources,
            &opts,
            Unanalyzable::Report,
            RestrictedActionBudget::with_limits(usize::MAX, 1),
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
                .filter(|finding| finding.line == 0
                    && finding.target.as_deref() == Some("unanalyzable"))
                .count(),
            expected_overflow,
            "one workflow-scoped budget diagnostic: {name}"
        );
        assert_eq!(
            scan.diagnostics
                .findings
                .iter()
                .filter(|finding| finding.message.contains("uses disallowed action"))
                .count(),
            expected_actions,
            "findings before exhaustion are preserved: {name}"
        );
        assert_eq!(
            scan.diagnostics.suppressed.len(),
            2,
            "suppressed action records are retained for directive auditing: {name}"
        );
        let mut findings = scan.diagnostics.findings;
        no_mistakes_rule_kernel::suppression::suppress_rule_findings_with_sources(
            &root,
            &mut findings,
            &sources,
        );
        if name.contains("step-suppression") {
            assert_eq!(
                findings.len(),
                2,
                "visible action and workflow blocker remain"
            );
            assert_eq!(
                findings.iter().filter(|finding| finding.line == 0).count(),
                1
            );
        } else {
            assert!(findings.is_empty(), "file suppression still applies");
        }
    }

    let rel = format!(".github/workflows/{step_suppression_name}");
    for (policy, name) in [
        (Unanalyzable::Advise, "advise"),
        (Unanalyzable::Ignore, "ignore"),
    ] {
        let scan = scan_workflow_with_budget(
            &root,
            &root.join(&rel),
            &rel,
            &sources,
            &opts,
            policy,
            RestrictedActionBudget::with_limits(usize::MAX, 1),
        );
        assert_eq!(
            scan.diagnostics
                .findings
                .iter()
                .filter(|finding| finding.line == 0)
                .count(),
            1,
            "known action overflow is blocking under {name}"
        );
        assert!(scan.diagnostics.advisories.is_empty());
        assert!(scan.unresolved_jobs.is_empty());
        let mut findings = scan.diagnostics.findings;
        no_mistakes_rule_kernel::suppression::suppress_rule_findings_with_sources(
            &root,
            &mut findings,
            &sources,
        );
        assert_eq!(
            findings.iter().filter(|finding| finding.line == 0).count(),
            1,
            "line-zero blocker remains under {name}"
        );
        assert_eq!(
            findings.len(),
            2,
            "visible action remains alongside blocker under {name}"
        );
    }
}

#[test]
fn displayed_label_summaries_stay_bounded_at_unicode_boundaries() {
    let large = "€".repeat(90);
    let display = super::display_label(&large);
    assert_eq!(display, format!("{}…", "€".repeat(85)));
    let labels = (0..20).map(|index| format!("label-{index:02}")).collect();
    let summary = super::label_summary(&labels);
    assert!(summary.ends_with("label-15, …"));
    assert!(!summary.contains("label-16"));
}

#[test]
fn suppressed_audit_cap_does_not_hide_later_unicode_action_violation() {
    use crate::codebase::rules::github_actions_runner_policy::scan::scan_workflow;
    use crate::codebase::ts_source::{FileInventory, SourceStore};
    use std::sync::Arc;

    let root = crate::test_support::rule_fixture_root(super::super::RULE_ID).join("action-budget");
    let names = ["audit-cap.yml", "audit-only.yml", "audit-file.yml"];
    let paths = names.map(|name| root.join(".github/workflows").join(name));
    let sources = SourceStore::new(Arc::new(FileInventory::from_paths(&paths)));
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
            let scan = scan_workflow(&root, &root.join(&rel), &rel, &sources, &opts, mode);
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
                .all(|record| record.reason.contains("detail budget was exhausted")));
            if expected == 1 {
                let finding = &scan.diagnostics.findings[0];
                assert_eq!(finding.line, 136);
                assert!(finding.message.contains("./.github/actions/Équipe/run"));
            }
        }
    }
}

#[test]
fn action_prefix_case_matching_does_not_split_unicode_scalars() {
    use crate::codebase::rules::github_actions_runner_policy::scan::scan_workflow;
    use crate::codebase::ts_source::{FileInventory, SourceStore};
    use std::sync::Arc;

    let root = crate::test_support::rule_fixture_root(super::super::RULE_ID).join("action-budget");
    let rel = ".github/workflows/unicode-prefix.yml";
    let path = root.join(rel);
    let sources = SourceStore::new(Arc::new(FileInventory::from_paths(std::slice::from_ref(
        &path,
    ))));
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
    let scan = scan_workflow(&root, &path, rel, &sources, &opts, Unanalyzable::Report);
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
    use crate::codebase::rules::github_actions_runner_policy::{
        diagnostics_with_files_and_sources, RULE_ID,
    };
    use crate::codebase::ts_source::{FileInventory, SourceStore};
    use crate::config::v2::NoMistakesConfig;
    use std::sync::Arc;

    let root = crate::test_support::rule_fixture_root(RULE_ID).join("audit-end");
    let mut config: NoMistakesConfig =
        serde_yaml::from_str(&std::fs::read_to_string(root.join("config.yml")).unwrap()).unwrap();
    config.rules[0].message = Some("x".repeat(1_048_577));
    let files = [root.join(".github/workflows/ci.yml")];
    let sources = SourceStore::new(Arc::new(FileInventory::from_paths(&files)));
    let report =
        diagnostics_with_files_and_sources(&root, &config, &files, &sources, true).unwrap();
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
    use crate::codebase::rules::github_actions_runner_policy::scan::scan_workflow;
    use crate::codebase::ts_source::{FileInventory, SourceStore};
    use std::sync::Arc;

    let root = crate::test_support::rule_fixture_root(super::super::RULE_ID).join("action-budget");
    let rel = ".github/workflows/canonical-action-reference.yml";
    let path = root.join(rel);
    let sources = SourceStore::new(Arc::new(FileInventory::from_paths(std::slice::from_ref(&path))));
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
    }).unwrap();

    let scan = scan_workflow(&root, &path, rel, &sources, &opts, Unanalyzable::Report);
    let lines: Vec<_> = scan.diagnostics.findings.iter().map(|finding| finding.line).collect();
    assert_eq!(lines, [5, 6, 7]);
}
