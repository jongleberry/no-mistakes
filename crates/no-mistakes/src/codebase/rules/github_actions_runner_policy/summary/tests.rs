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
            ("build".into(), "fleet".into()),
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
    let unresolved = UnresolvedContext::new(&workflows, &excluded_workflows, &jobs);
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
        "FLEET".into(),
        BTreeMap::from([(job("other.yml", "rogue"), 9)]),
    )]);
    check_exact_label_jobs(
        &opts,
        &actual,
        &BTreeMap::new(),
        &BTreeMap::new(),
        &BTreeMap::new(),
        &unresolved,
        &mut diag,
    );
    assert_eq!(diag.findings.len(), 2);
    assert!(diag.findings[1].message.contains("other.yml:rogue"));
}

#[test]
fn exact_label_jobs_report_empty_allowlists_and_missing_expected_jobs() {
    let empty = compile(Options {
        exact_label_jobs: BTreeMap::from([("fleet".into(), Vec::new())]),
        ..Options::default()
    })
    .unwrap();
    let actual = BTreeMap::from([(
        "FLEET".into(),
        BTreeMap::from([(job("ci.yml", "unexpected"), 12)]),
    )]);
    let workflows = BTreeSet::new();
    let excluded_workflows = BTreeSet::new();
    let jobs = BTreeSet::new();
    let unresolved = UnresolvedContext::new(&workflows, &excluded_workflows, &jobs);
    let mut diag = AnalysisDiagnostics::default();
    check_exact_label_jobs(
        &empty,
        &actual,
        &BTreeMap::new(),
        &BTreeMap::new(),
        &BTreeMap::new(),
        &unresolved,
        &mut diag,
    );
    assert_eq!(diag.findings.len(), 1);
    assert!(diag.findings[0].message.contains("restricted by exactLabelJobs to no jobs"));

    let expected = compile(Options {
        exact_label_jobs: BTreeMap::from([(
            "fleet".into(),
            vec!["ci.yml:build".into(), "nightly.yml:eval".into()],
        )]),
        ..Options::default()
    })
    .unwrap();
    diag.findings.clear();
    check_exact_label_jobs(
        &expected,
        &BTreeMap::new(),
        &BTreeMap::new(),
        &BTreeMap::from([(job("ci.yml", "build"), 23)]),
        &BTreeMap::from([("nightly.yml".into(), 8)]),
        &unresolved,
        &mut diag,
    );
    assert_eq!(diag.findings.len(), 2);
    assert_eq!(diag.findings[0].file, ".github/workflows/ci.yml");
    assert_eq!(diag.findings[0].line, 23);
    assert_eq!(diag.findings[1].file, ".github/workflows/nightly.yml");
    assert_eq!(diag.findings[1].line, 8);
}

#[test]
fn workflow_uses_unicode_runner_identity_for_restrictions_and_exact_membership() {
    use crate::codebase::rules::github_actions_runner_policy::{diagnostics_with_files_and_sources, RULE_ID};
    use crate::codebase::ts_source::{FileInventory, SourceStore};
    use std::sync::Arc;

    let root = crate::test_support::rule_fixture_root(RULE_ID)
        .join("label-identity")
        .canonicalize()
        .unwrap();
    let paths = [root.join(".github/workflows/ci.yml")];
    let sources = SourceStore::new(Arc::new(FileInventory::from_paths(&paths)));
    let config = serde_yaml::from_str(
        "rules:\n  - rule: github-actions-runner-policy\n    scope: repository\n    options:\n      allowedLabels: ['fléét-σ']\n      exactLabelJobs: {'fléét-σ': ['ci.yml:build']}\n      restrictedLabels: {'fléét-σ': {disallowServices: true}}\n",
    ).unwrap();
    let diagnostics = diagnostics_with_files_and_sources(&root, &config, &paths, &sources, false).unwrap();
    assert_eq!(diagnostics.findings.len(), 2, "{:?}", diagnostics.findings);
    assert!(diagnostics.findings.iter().any(|finding| finding.message.contains("disallowed runner label")));
    assert!(diagnostics.findings.iter().any(|finding| finding.message.contains("must not declare `services`")));
    assert!(diagnostics.advisories.is_empty());
}
