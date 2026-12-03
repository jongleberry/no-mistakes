use super::super::locations::WorkflowLocations;
use super::super::options::{compile, Options, RestrictedLabelPolicy, WorkflowJob};
use super::super::scan::WorkflowScan;
use super::{check_allowed_labels, check_required_jobs, check_restricted_labels, RestrictedJobCtx};
use crate::config::v2::Unanalyzable;
use crate::codebase::yaml_document::Document;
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
