use super::*;
use crate::runner_policy::options::{compile, Options, RequiredJobKey};
use crate::runner_policy::policy::RestrictedActionBudget;
use crate::runner_policy::scan::finding;
use crate::runner_policy::RULE_ID;
use no_mistakes_rule_kernel::suppression::{
    SuppressedFinding, SuppressionDirective, SuppressionDirectiveKind,
};

fn empty_scan(workflow: &str) -> WorkflowScan {
    WorkflowScan {
        workflow: workflow.to_string(),
        jobs_line: 3,
        job_lines: BTreeMap::new(),
        label_jobs: Vec::new(),
        matched_required: BTreeSet::new(),
        unresolved_workflow: false,
        unresolved_jobs: BTreeSet::new(),
        fixed_unresolved_labels: BTreeMap::new(),
        restricted_action_budget: RestrictedActionBudget::default(),
        diagnostics: AnalysisDiagnostics::default(),
    }
}

fn suppressed(line: Option<usize>, reason: &str) -> SuppressedFinding {
    SuppressedFinding {
        domain: "filesystem".to_string(),
        rule: RULE_ID.to_string(),
        file: ".github/workflows/ci.yml".to_string(),
        source_file: ".github/workflows/ci.yml".to_string(),
        line,
        reason: reason.to_string(),
        directive: SuppressionDirective {
            kind: SuppressionDirectiveKind::Line,
            line: line.unwrap_or(1),
        },
        native_advisory: false,
    }
}

#[test]
fn aggregation_folds_scans_tracks_coverage_and_runs_cross_workflow_checks() {
    let raw: Options = serde_yaml::from_str(
        "allowedLabels: [fleet-small]\nrequiredJobs:\n  ci.yml:build: fleet-small\nexactLabelJobs:\n  fleet-small: [ci.yml:build]\n",
    )
    .unwrap();
    let opts = compile(raw).unwrap();

    let mut present = empty_scan("ci.yml");
    present
        .matched_required
        .insert(RequiredJobKey::WorkflowJob(WorkflowJob {
            workflow: "ci.yml".to_string(),
            job: "build".to_string(),
        }));
    present.label_jobs.push((
        "FLEET-SMALL".to_string(),
        WorkflowJob {
            workflow: "ci.yml".to_string(),
            job: "build".to_string(),
        },
        8,
    ));
    let (clean, covered) = aggregate_rule_application(
        vec![present],
        &opts,
        &BTreeSet::new(),
        &BTreeSet::new(),
        None,
    );
    assert!(covered);
    assert!(clean.findings.is_empty());

    let missing_raw: Options = serde_yaml::from_str(
        "allowedLabels: [fleet-small]\nrequiredJobs:\n  ci.yml:deploy: fleet-small\nexactLabelJobs:\n  fleet-small: [ci.yml:build]\n",
    )
    .unwrap();
    let missing_opts = compile(missing_raw).unwrap();
    let mut wrong_job = empty_scan("ci.yml");
    wrong_job.job_lines.insert("build".to_string(), 12);
    wrong_job.label_jobs.push((
        "fleet-small".to_string(),
        WorkflowJob {
            workflow: "ci.yml".to_string(),
            job: "extra".to_string(),
        },
        15,
    ));
    let (report, covered) = aggregate_rule_application(
        vec![wrong_job],
        &missing_opts,
        &BTreeSet::new(),
        &BTreeSet::new(),
        None,
    );
    assert!(covered);
    assert_eq!(report.findings.len(), 3);

    for (unresolved_wf, unresolved_job, excluded) in [
        (true, false, BTreeSet::new()),
        (false, true, BTreeSet::new()),
        (false, false, BTreeSet::from(["other.yml".to_string()])),
    ] {
        let mut scan = empty_scan("ci.yml");
        scan.unresolved_workflow = unresolved_wf;
        if unresolved_job {
            scan.unresolved_jobs.insert(WorkflowJob {
                workflow: "ci.yml".to_string(),
                job: "build".to_string(),
            });
        }
        let (_, covered) =
            aggregate_rule_application(vec![scan], &opts, &excluded, &BTreeSet::new(), None);
        assert!(!covered);
    }
}

#[test]
fn apply_rule_message_overrides_non_zero_and_non_compact_entries_only() {
    let raw: Options = serde_yaml::from_str("allowedLabels: [fleet-small]\n").unwrap();
    let opts = compile(raw).unwrap();
    let mut scan = empty_scan("ci.yml");
    scan.diagnostics.findings.push(finding(
        ".github/workflows/ci.yml",
        0,
        "global",
        "keep zero finding".to_string(),
    ));
    scan.diagnostics.findings.push(finding(
        ".github/workflows/ci.yml",
        7,
        "job",
        "orig finding".to_string(),
    ));
    scan.diagnostics.advisories.push(finding(
        ".github/workflows/ci.yml",
        0,
        "global",
        "keep zero adv".to_string(),
    ));
    scan.diagnostics.advisories.push(finding(
        ".github/workflows/ci.yml",
        9,
        "job",
        "orig adv".to_string(),
    ));
    scan.diagnostics
        .suppressed
        .push(suppressed(Some(0), "keep zero suppressed"));
    scan.diagnostics
        .suppressed
        .push(suppressed(Some(5), COMPACT_REASON));
    scan.diagnostics
        .suppressed
        .push(suppressed(Some(6), "orig suppressed"));

    let (app, _) = aggregate_rule_application(
        vec![scan],
        &opts,
        &BTreeSet::new(),
        &BTreeSet::new(),
        Some("custom rule message"),
    );
    assert_eq!(
        app.findings[0].message,
        ".github/workflows/ci.yml:0: keep zero finding"
    );
    assert_eq!(
        app.findings[1].message,
        "custom rule message: .github/workflows/ci.yml:7: orig finding"
    );
    assert_eq!(
        app.advisories[0].message,
        ".github/workflows/ci.yml:0: keep zero adv"
    );
    assert!(
        app.advisories[1]
            .message
            .starts_with("custom rule message: ")
            && app.advisories[1].message.ends_with("orig adv")
    );
    assert_eq!(app.suppressed[0].reason, "keep zero suppressed");
    assert_eq!(app.suppressed[1].reason, COMPACT_REASON);
    assert_eq!(
        app.suppressed[2].reason,
        "custom rule message: orig suppressed"
    );
}
