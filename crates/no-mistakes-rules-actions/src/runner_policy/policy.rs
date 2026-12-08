use super::locations::WorkflowLocations;
use super::options::{CompiledOptions, RequiredJobKey, WorkflowJob};
use super::scan::{finding, WorkflowScan};
use crate::yaml_document::Document;
use no_mistakes_rule_kernel::file_diagnostics::{AnalysisDiagnostics, Unanalyzable};
use std::{borrow::Cow, collections::BTreeSet};

#[path = "policy_actions.rs"]
mod actions;
pub use actions::{
    check_restricted_labels, check_restricted_labels_with_budget, RestrictedActionBudget,
};

pub fn check_allowed_labels(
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

pub fn check_required_jobs(
    rel: &str,
    wj: &WorkflowJob,
    line: usize,
    labels: &BTreeSet<String>,
    opts: &CompiledOptions,
    out: &mut WorkflowScan,
    membership_known: bool,
) {
    if opts.required_jobs.is_empty() {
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
        if labels.is_empty() {
            out.diagnostics.findings.push(finding(
                rel,
                line,
                &wj.job,
                format!(
                    "job `{}` has no surviving matrix combinations (expected on `{required}`). Ensure at least one combination runs on `{required}` or update requiredJobs.",
                    wj.job
                ),
            ));
        } else if labels.iter().any(|label| label != required) {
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
    let mut summary = labels
        .iter()
        .take(MAX_SHOWN)
        .map(|label| display_label(label))
        .collect::<Vec<_>>()
        .join(", ");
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

pub struct RestrictedJobCtx<'a> {
    pub rel: &'a str,
    pub job_id: &'a str,
    pub doc: &'a Document,
    pub job: usize,
    pub locations: &'a WorkflowLocations,
    pub unanalyzable: Unanalyzable,
}

#[cfg(test)]
mod tests;
