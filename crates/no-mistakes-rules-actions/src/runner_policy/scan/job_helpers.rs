use super::super::options::{label_identity, CompiledOptions, WorkflowJob};
use super::{finding, JobInput, Unanalyzable, WorkflowScan};
use crate::reusable_reference::{
    canonical_local_or_repo_call_target, canonical_remote_call_target,
};
use std::collections::BTreeSet;

pub(super) fn report_missing_runs_on(
    input: &JobInput<'_>,
    wj: WorkflowJob,
    policy: Unanalyzable,
    out: &mut WorkflowScan,
) {
    let uses = input.doc.field(input.job, "uses");
    let callable = uses
        .and_then(|id| input.doc.scalar(id))
        .is_some_and(reusable_reference);
    if !callable {
        let line = input.locations.job_line(input.job_id);
        let detail = if uses.is_some() {
            format!(
                "job `{}` has no `runs-on` and its `uses` is not a static workflow reference.",
                input.job_id
            )
        } else {
            format!(
                "job `{}` declares neither `runs-on` nor `uses`.",
                input.job_id
            )
        };
        out.unresolved_jobs.insert(wj);
        out.diagnostics
            .unanalyzable(policy, finding(input.rel, line, input.job_id, detail));
    }
}

pub(super) fn record_exact_label_jobs(
    rel: &str,
    runs_on_line: usize,
    labels: &BTreeSet<String>,
    membership_known: bool,
    wj: &WorkflowJob,
    opts: &CompiledOptions,
    out: &mut WorkflowScan,
) {
    for label in labels {
        let Some(configured) = opts.exact_label_index.get(&label_identity(label)) else {
            continue;
        };
        if membership_known {
            out.label_jobs
                .push((configured.clone(), wj.clone(), runs_on_line));
        } else if !opts.exact_label_jobs[configured].contains(wj) {
            out.diagnostics.findings.push(finding(
                rel,
                runs_on_line,
                &wj.job,
                format!(
                    "job `{}` runs on `{configured}`, which is restricted by exactLabelJobs. Move the job to another allowed runner label or update exactLabelJobs.",
                    wj.display()
                ),
            ));
        }
    }
}

fn reusable_reference(value: &str) -> bool {
    let value = value.trim();
    !value.contains("${{")
        && !value.chars().any(char::is_whitespace)
        && (canonical_remote_call_target(value)
            || (!value.contains('@') && canonical_local_or_repo_call_target(value)))
}
