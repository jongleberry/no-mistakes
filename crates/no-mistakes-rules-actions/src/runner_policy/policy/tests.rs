use super::super::locations::WorkflowLocations;
use super::super::options::{compile, Options, RestrictedLabelPolicy, WorkflowJob};
use super::super::scan::WorkflowScan;
use super::{check_allowed_labels, check_required_jobs, check_restricted_labels, RestrictedJobCtx};
use crate::runner_policy::tests::fixture_root;
use crate::yaml_document::Document;
use no_mistakes_rule_kernel::file_diagnostics::{AnalysisDiagnostics, Unanalyzable};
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
    let path = fixture_root().join("services/boundaries.yml");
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
    let path = fixture_root().join("services/boundaries.yml");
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
    let path = fixture_root().join("services/actions.yml");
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
fn bare_required_job_reports_proven_empty_matrix_alongside_compliant_workflow() {
    use super::super::aggregate::aggregate_rule_application;
    use super::super::scan::scan_loaded_workflow;

    let opts = compile(Options {
        required_jobs: BTreeMap::from([("build".into(), "fleet-small".into())]),
        ..Options::default()
    })
    .unwrap();
    let compliant = Document::parse_single_with_scalars(
        "jobs:\n  build:\n    runs-on: fleet-small\n    steps:\n      - run: echo ok\n",
    )
    .ok()
    .unwrap();
    let empty_matrix = Document::parse_single_with_scalars(
        "jobs:\n  build:\n    runs-on: fleet-small\n    strategy:\n      matrix:\n        os: [linux]\n        exclude: [{os: linux}]\n    steps:\n      - run: echo empty\n",
    )
    .ok()
    .unwrap();
    let scans = vec![
        scan_loaded_workflow(
            ".github/workflows/a.yml",
            Ok(&compliant),
            &opts,
            Unanalyzable::Report,
            Default::default(),
            None,
            None,
        ),
        scan_loaded_workflow(
            ".github/workflows/b.yml",
            Ok(&empty_matrix),
            &opts,
            Unanalyzable::Report,
            Default::default(),
            None,
            None,
        ),
    ];
    let (app, covered) =
        aggregate_rule_application(scans, &opts, &BTreeSet::new(), &BTreeSet::new(), None);
    assert!(covered);
    assert_eq!(app.findings.len(), 1, "{:?}", app.findings);
    assert_eq!(app.findings[0].file, ".github/workflows/b.yml");
    assert_eq!(app.findings[0].line, 3);
    assert!(app.findings[0]
        .message
        .contains("has no surviving matrix combinations"));
}

#[test]
fn fixed_literal_runner_with_dynamic_include_reports_impossible_exact_label_job() {
    use super::super::aggregate::aggregate_rule_application;
    use super::super::scan::scan_loaded_workflow;

    let opts = compile(Options {
        exact_label_jobs: BTreeMap::from([("fleet-large".into(), vec!["ci.yml:build".into()])]),
        ..Options::default()
    })
    .unwrap();
    let doc = Document::parse_single_with_scalars(
        "jobs:\n  build:\n    runs-on: fleet-small\n    strategy:\n      matrix:\n        os: [linux]\n        include: ${{ fromJSON(inputs.extra) }}\n    steps:\n      - run: echo build\n",
    )
    .ok()
    .unwrap();
    for mode in [Unanalyzable::Advise, Unanalyzable::Ignore] {
        let scan = scan_loaded_workflow(
            ".github/workflows/ci.yml",
            Ok(&doc),
            &opts,
            mode,
            Default::default(),
            None,
            None,
        );
        let (app, _) =
            aggregate_rule_application(vec![scan], &opts, &BTreeSet::new(), &BTreeSet::new(), None);
        assert_eq!(app.findings.len(), 1, "{mode:?}: {:?}", app.findings);
        assert!(app.findings[0]
            .message
            .contains("exactLabelJobs expects `ci.yml:build` to run on `fleet-large`"));
        assert_eq!(
            app.advisories.len(),
            usize::from(mode == Unanalyzable::Advise)
        );
    }
}
