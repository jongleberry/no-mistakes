use super::locations::WorkflowLocations;
use super::options::{compile, Options, RestrictedLabelPolicy, WorkflowJob};
use super::policy::{
    check_allowed_labels, check_required_jobs, check_restricted_labels, RestrictedJobCtx,
};
use super::scan::WorkflowScan;
use super::summary::{check_exact_label_jobs, check_missing_required, UnresolvedContext};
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
fn option_compilation_trims_values_and_rejects_normalized_conflicts() {
    let opts = compile(Options {
        allowed_labels: Some(vec![" fleet ".into()]),
        required_jobs: BTreeMap::from([(" ./ci.yml:build ".into(), " fleet ".into())]),
        exact_label_jobs: BTreeMap::from([(" gpu ".into(), vec![" ./ci.yml:build ".into()])]),
        restricted_labels: BTreeMap::from([(
            " fleet ".into(),
            RestrictedLabelPolicy {
                disallow_services: true,
                disallowed_action_prefixes: vec![" docker:// ".into()],
            },
        )]),
        exclude_paths: vec![".github/workflows/skip*.yml".into()],
    })
    .unwrap();
    assert_eq!(
        opts.allowed_labels.unwrap(),
        BTreeSet::from(["fleet".into()])
    );
    assert_eq!(opts.required_jobs.values().next().unwrap(), "fleet");
    assert_eq!(
        opts.exact_label_jobs["gpu"],
        BTreeSet::from([job("ci.yml", "build")])
    );
    assert_eq!(
        opts.restricted_labels["fleet"].disallowed_action_prefixes,
        ["docker://"]
    );
    assert!(opts.exclude_paths.is_match(".github/workflows/skip-ci.yml"));

    for raw in [
        serde_json::json!({"requiredJobs": {"ci.yml:build": "a", "./ci.yml:build": "b"}}),
        serde_json::json!({"exactLabelJobs": {"gpu": [], " GPU ": []}}),
        serde_json::json!({"restrictedLabels": {"gpu": {}, " GPU ": {}}}),
        serde_json::json!({"restrictedLabels": {"gpu": {"disallowedActionPrefixes": [""]}}}),
    ] {
        let opts: Options = serde_json::from_value(raw).unwrap();
        assert!(compile(opts).is_err());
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
    for (yaml, expected) in [
        ("services: null\nsteps: []", 0),
        (
            "services: {}\nsteps: [null, {uses: actions/checkout@v1}]",
            0,
        ),
        (
            "services: {db: {image: postgres}}\nsteps: [{uses: ' docker://alpine '}]",
            2,
        ),
        ("services: invalid\nsteps: invalid", 1),
    ] {
        let mapping = serde_yaml::from_str(yaml).unwrap();
        let ctx = RestrictedJobCtx {
            rel: ".github/workflows/ci.yml",
            job_id: "build",
            job: &mapping,
            locations: &locations,
            unanalyzable: Unanalyzable::Report,
        };
        let mut diag = AnalysisDiagnostics::default();
        check_restricted_labels(&ctx, &BTreeSet::from(["FLEET".into()]), &opts, &mut diag);
        assert_eq!(diag.findings.len(), expected, "{yaml}");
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

#[test]
fn missing_and_exact_jobs_honor_unresolved_and_excluded_boundaries() {
    let opts = compile(Options {
        required_jobs: BTreeMap::from([
            ("ci.yml:build".into(), "fleet".into()),
            ("deploy".into(), "fleet".into()),
            ("skip.yml:test".into(), "fleet".into()),
        ]),
        exact_label_jobs: BTreeMap::from([(
            "fleet".into(),
            vec!["ci.yml:build".into(), "skip.yml:test".into()],
        )]),
        exclude_paths: vec![".github/workflows/skip.yml".into()],
        ..Options::default()
    })
    .unwrap();
    let workflows = BTreeSet::new();
    let excluded_workflows = BTreeSet::new();
    let jobs = BTreeSet::from([job("ci.yml", "build")]);
    let unresolved = UnresolvedContext {
        workflows: &workflows,
        excluded_workflows: &excluded_workflows,
        jobs: &jobs,
    };
    let mut diag = AnalysisDiagnostics::default();
    check_missing_required(
        &opts,
        &BTreeSet::new(),
        &BTreeMap::new(),
        &unresolved,
        &mut diag,
    );
    assert_eq!(diag.findings.len(), 1);
    assert!(diag.findings[0].message.contains("required job `deploy`"));
    let actual = BTreeMap::from([(
        "fleet".into(),
        BTreeMap::from([(job("other.yml", "rogue"), 9)]),
    )]);
    check_exact_label_jobs(
        &opts,
        &actual,
        &BTreeMap::new(),
        &BTreeMap::new(),
        &unresolved,
        &mut diag,
    );
    assert_eq!(diag.findings.len(), 2);
    assert!(diag.findings[1].message.contains("other.yml:rogue"));
}
