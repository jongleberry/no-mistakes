use super::locations::WorkflowLocations;
use super::options::{CompiledOptions, RequiredJobKey, WorkflowJob};
use super::scan::{finding, WorkflowScan};
use crate::codebase::yaml_document::Document;
use crate::config::v2::Unanalyzable;
use no_mistakes_rule_kernel::file_diagnostics::AnalysisDiagnostics;
use std::{borrow::Cow, collections::BTreeSet};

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
    let mut allowed_list = None;
    for label in labels {
        if !allowed.contains(label) {
            let allowed_list = allowed_list.get_or_insert_with(|| label_summary(allowed));
            let shown = display_label(label);
            diagnostics.findings.push(finding(
                rel,
                line,
                job_id,
                format!(
                    "job `{job_id}` runs on disallowed runner label `{shown}`. Use one of the allowed labels: {allowed_list}."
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
    membership_known: bool,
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
        if membership_known {
            out.matched_required.insert(key);
        }
        if labels.iter().any(|label| label != required) {
            let found = label_summary(labels);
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

fn label_summary(labels: &BTreeSet<String>) -> String {
    const MAX_SHOWN: usize = 16;
    let mut summary = labels.iter().take(MAX_SHOWN).map(|label| display_label(label))
        .collect::<Vec<_>>().join(", ");
    if labels.len() > MAX_SHOWN {
        summary.push_str(", …");
    }
    summary
}

fn display_label(label: &str) -> Cow<'_, str> {
    const MAX_LABEL_BYTES: usize = 256;
    if label.len() <= MAX_LABEL_BYTES {
        Cow::Borrowed(label)
    } else {
        let end = label.floor_char_boundary(MAX_LABEL_BYTES);
        Cow::Owned(format!("{}…", &label[..end]))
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
