use super::super::options::{label_identity, CompiledOptions, RequiredJobKey, WorkflowJob};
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

// A dynamic axis cannot change a fixed label. Only an expected assignment
// needs evidence that a row survives, even without an allowlist.
pub(super) fn requires_membership(
    opts: &CompiledOptions,
    job: &WorkflowJob,
    dynamic: bool,
) -> bool {
    if opts.required_jobs.is_empty()
        && opts.exact_label_jobs.is_empty()
        && opts.restricted_labels.is_empty()
    {
        return !dynamic && opts.allowed_labels.is_none();
    }
    !dynamic
        || opts
            .required_jobs
            .contains_key(&RequiredJobKey::WorkflowJob(job.clone()))
        || opts
            .required_jobs
            .contains_key(&RequiredJobKey::AnyWorkflow(job.job.clone()))
        || opts
            .exact_label_jobs
            .values()
            .any(|jobs| jobs.contains(job))
}

// Stay conservative for projection limits, malformed matrices and merge keys.
pub(super) fn dynamic_matrix(job: &serde_yaml::Mapping) -> bool {
    fn expression(value: &serde_yaml::Value) -> bool {
        value
            .as_str()
            .is_some_and(|raw| raw.trim().starts_with("${{") && raw.trim().ends_with("}}"))
    }
    let Some(matrix) = job
        .get("strategy")
        .and_then(|strategy| strategy.get("matrix"))
    else {
        return false;
    };
    expression(matrix)
        || matrix.as_mapping().is_some_and(|axes| {
            !axes.contains_key("<<")
                && axes.values().any(expression)
                && axes
                    .values()
                    .all(|axis| axis.is_sequence() || expression(axis))
        })
}

pub(super) fn uncertainty(job: &str, reason: &str, fixed_label: bool) -> String {
    if fixed_label {
        format!("job `{job}` has a fixed runner label, but cannot verify that any matrix row survives ({reason}). Provide a static matrix to verify the expected assignment.")
    } else {
        format!("cannot verify runner label for job `{job}` ({reason}).")
    }
}
