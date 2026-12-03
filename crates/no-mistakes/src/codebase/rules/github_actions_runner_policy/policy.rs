use super::locations::WorkflowLocations;
use super::options::{CompiledOptions, RequiredJobKey, WorkflowJob};
use super::scan::{finding, WorkflowScan};
use crate::codebase::yaml_document::Document;
use crate::config::v2::Unanalyzable;
use no_mistakes_rule_kernel::file_diagnostics::AnalysisDiagnostics;
use std::collections::BTreeSet;

#[path = "policy_actions.rs"]
mod actions;
pub(in crate::codebase::rules::github_actions_runner_policy) use actions::{
    check_restricted_labels_with_budget, RestrictedActionBudget,
};
#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
pub(in crate::codebase::rules::github_actions_runner_policy) use actions::check_restricted_labels;

pub(super) fn check_allowed_labels(
    rel: &str,
    job_id: &str,
    line: usize,
    labels: &BTreeSet<String>,
    opts: &CompiledOptions,
    diagnostics: &mut AnalysisDiagnostics,
) {
    let Some(allowed) = &opts.allowed_labels else {
        return;
    };
    let allowed_list = allowed.iter().cloned().collect::<Vec<_>>().join(", ");
    for label in labels {
        if !allowed.contains(label) {
            diagnostics.findings.push(finding(
                rel,
                line,
                job_id,
                format!(
                    "job `{job_id}` runs on disallowed runner label `{label}`. Use one of the allowed labels: {allowed_list}."
                ),
            ));
        }
    }
}

pub(super) fn check_required_jobs(
    rel: &str,
    wj: &WorkflowJob,
    line: usize,
    labels: &BTreeSet<String>,
    opts: &CompiledOptions,
    out: &mut WorkflowScan,
) {
    if opts.required_jobs.is_empty() || labels.is_empty() {
        return;
    }
    let keys = [
        RequiredJobKey::WorkflowJob(wj.clone()),
        RequiredJobKey::AnyWorkflow(wj.job.clone()),
    ];
    for key in keys {
        let Some(required) = opts.required_jobs.get(&key) else {
            continue;
        };
        out.matched_required.insert(key);
        if labels.iter().any(|label| label != required) {
            let found = labels.iter().cloned().collect::<Vec<_>>().join(", ");
            out.diagnostics.findings.push(finding(
                rel,
                line,
                &wj.job,
                format!(
                    "job `{}` must run on `{required}` (found `{found}`). Set `runs-on: {required}` or update requiredJobs.",
                    wj.job
                ),
            ));
        }
    }
}

pub(super) struct RestrictedJobCtx<'a> {
    pub(super) rel: &'a str,
    pub(super) job_id: &'a str,
    pub(super) doc: &'a Document,
    pub(super) job: usize,
    pub(super) locations: &'a WorkflowLocations,
    pub(super) unanalyzable: Unanalyzable,
}

#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
mod tests;
