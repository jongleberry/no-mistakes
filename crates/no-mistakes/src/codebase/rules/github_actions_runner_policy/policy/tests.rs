use super::super::locations::WorkflowLocations;
use super::super::options::{compile, Options, RestrictedLabelPolicy, WorkflowJob};
use super::super::scan::WorkflowScan;
use super::{
    check_allowed_labels, check_required_jobs, check_restricted_labels,
    check_restricted_labels_with_budget, RestrictedActionBudget, RestrictedJobCtx,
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
        check_restricted_labels(&ctx, &BTreeSet::from(["FLEET".into()]), &opts, &mut diag);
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
    for (name, expected) in [("mixed_case", 2), ("unicode", 1), ("no_steps", 0)] {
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
            &BTreeSet::from(["FLEET".into()]),
            &opts,
            &mut diagnostics,
        );
        assert_eq!(diagnostics.findings.len(), expected, "{name}");
        assert!(diagnostics
            .findings
            .iter()
            .all(|f| f.message.contains("uses disallowed action")));
    }
}

#[test]
fn restricted_action_budget_is_shared_across_aliased_jobs_and_preserves_findings() {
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
    let path = crate::test_support::rule_fixture_root(super::super::RULE_ID)
        .join("services/action-budget.yml");
    let doc = Document::parse_with_scalars(&std::fs::read_to_string(path).unwrap()).unwrap();
    let locations = WorkflowLocations::collect("");
    let jobs = doc.field(doc.roots()[0], "jobs").unwrap();
    let mut budget = RestrictedActionBudget::with_limits(55, 4);
    let mut diagnostics = AnalysisDiagnostics::default();

    for name in ["first", "second", "third"] {
        let ctx = RestrictedJobCtx {
            rel: ".github/workflows/ci.yml",
            job_id: name,
            doc: &doc,
            job: doc.field(jobs, name).unwrap(),
            locations: &locations,
            unanalyzable: Unanalyzable::Report,
        };
        check_restricted_labels_with_budget(
            &ctx,
            &BTreeSet::from(["FLEET".into()]),
            &opts,
            &mut budget,
            &mut diagnostics,
        );
    }

    assert_eq!(
        diagnostics
            .findings
            .iter()
            .filter(|finding| finding.message.contains("uses disallowed action"))
            .count(),
        1
    );
    assert_eq!(
        diagnostics
            .findings
            .iter()
            .filter(|finding| finding.message.contains("exceeded their per-workflow budget"))
            .count(),
        1
    );

    let ctx = RestrictedJobCtx {
        rel: ".github/workflows/ci.yml",
        job_id: "first",
        doc: &doc,
        job: doc.field(jobs, "first").unwrap(),
        locations: &locations,
        unanalyzable: Unanalyzable::Report,
    };
    let mut diagnostics = AnalysisDiagnostics::default();
    let mut budget = RestrictedActionBudget::with_limits(usize::MAX, 1);
    check_restricted_labels_with_budget(
        &ctx,
        &BTreeSet::from(["FLEET".into()]),
        &opts,
        &mut budget,
        &mut diagnostics,
    );
    assert_eq!(
        diagnostics
            .findings
            .iter()
            .filter(|finding| finding.message.contains("uses disallowed action"))
            .count(),
        1
    );
    assert_eq!(
        diagnostics
            .findings
            .iter()
            .filter(|finding| finding.message.contains("exceeded their per-workflow budget"))
            .count(),
        1
    );
}
