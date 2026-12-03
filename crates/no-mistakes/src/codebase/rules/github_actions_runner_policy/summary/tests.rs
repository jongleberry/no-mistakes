use super::super::options::{compile, Options, WorkflowJob};
use super::{check_exact_label_jobs, check_missing_required, UnresolvedContext};
use no_mistakes_rule_kernel::file_diagnostics::AnalysisDiagnostics;
use std::collections::{BTreeMap, BTreeSet};

fn job(workflow: &str, name: &str) -> WorkflowJob {
    WorkflowJob {
        workflow: workflow.into(),
        job: name.into(),
    }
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
