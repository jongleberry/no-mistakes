use super::options::{label_identity, CompiledOptions, WorkflowJob};
use super::scan::WorkflowScan;
use super::summary::{check_exact_label_jobs, check_missing_required, UnresolvedContext};
use super::suppression_accounting::COMPACT_REASON;
use no_mistakes_rule_kernel::config::rules::entry_message::with_message;
use no_mistakes_rule_kernel::file_diagnostics::AnalysisDiagnostics;
use std::collections::{BTreeMap, BTreeSet};

pub fn aggregate_rule_application(
    scans: Vec<WorkflowScan>,
    opts: &CompiledOptions,
    excluded_workflows: &BTreeSet<String>,
    out_of_scope_workflows: &BTreeSet<String>,
    message: Option<&str>,
) -> (AnalysisDiagnostics, bool) {
    let mut app = AnalysisDiagnostics::default();
    let (mut workflow_lines, mut job_lines) = (BTreeMap::new(), BTreeMap::new());
    let mut actual_by_label = BTreeMap::<String, BTreeMap<WorkflowJob, usize>>::new();
    let mut matched_required = BTreeSet::new();
    let (mut unresolved_workflows, mut unresolved_jobs) = (BTreeSet::new(), BTreeSet::new());
    let mut fixed_unresolved_labels = BTreeMap::new();
    for scan in scans {
        if scan.unresolved_workflow {
            unresolved_workflows.insert(scan.workflow.clone());
        }
        unresolved_jobs.extend(scan.unresolved_jobs);
        fixed_unresolved_labels.extend(scan.fixed_unresolved_labels);
        workflow_lines.insert(scan.workflow.clone(), scan.jobs_line);
        for (job, line) in scan.job_lines {
            job_lines.insert(
                WorkflowJob {
                    workflow: scan.workflow.clone(),
                    job,
                },
                line,
            );
        }
        for (label, wj, line) in scan.label_jobs {
            actual_by_label
                .entry(label_identity(&label))
                .or_default()
                .insert(wj, line);
        }
        matched_required.extend(scan.matched_required);
        app.append(scan.diagnostics);
    }
    let unresolved = UnresolvedContext::new(
        &unresolved_workflows,
        excluded_workflows,
        out_of_scope_workflows,
        &unresolved_jobs,
    );
    let covered = excluded_workflows.is_empty()
        && unresolved_workflows.is_empty()
        && unresolved_jobs.is_empty();
    check_missing_required(
        opts,
        &matched_required,
        &workflow_lines,
        &unresolved,
        &mut app,
    );
    check_exact_label_jobs(
        opts,
        &actual_by_label,
        &fixed_unresolved_labels,
        &job_lines,
        &workflow_lines,
        &unresolved,
        &mut app,
    );
    apply_rule_message(message, &mut app);
    (app, covered)
}

fn apply_rule_message(message: Option<&str>, app: &mut AnalysisDiagnostics) {
    let Some(message) = message else { return };
    for item in app.findings.iter_mut().chain(&mut app.advisories) {
        if item.line != 0 {
            item.message = with_message(Some(message), std::mem::take(&mut item.message));
        }
    }
    for item in &mut app.suppressed {
        if item.line != Some(0) && item.reason != COMPACT_REASON {
            item.reason = with_message(Some(message), std::mem::take(&mut item.reason));
        }
    }
}

#[cfg(test)]
mod tests;
