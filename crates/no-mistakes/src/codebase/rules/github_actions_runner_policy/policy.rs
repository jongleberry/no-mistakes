use super::locations::WorkflowLocations;
use super::options::{CompiledOptions, RequiredJobKey, RestrictedLabelPolicy, WorkflowJob};
use super::scan::{finding, WorkflowScan};
use no_mistakes_rule_kernel::file_diagnostics::AnalysisDiagnostics;
use serde_yaml::{Mapping, Value};
use std::collections::BTreeSet;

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

pub(super) fn check_restricted_labels(
    rel: &str,
    job_id: &str,
    job: &Mapping,
    locations: &WorkflowLocations,
    labels: &BTreeSet<String>,
    opts: &CompiledOptions,
    diagnostics: &mut AnalysisDiagnostics,
) {
    for label in labels {
        for (restricted_label, policy) in &opts.restricted_labels {
            if restricted_label.eq_ignore_ascii_case(label) {
                check_restricted_label(rel, job_id, label, job, locations, policy, diagnostics);
            }
        }
    }
}

fn check_restricted_label(
    rel: &str,
    job_id: &str,
    label: &str,
    job: &Mapping,
    locations: &WorkflowLocations,
    policy: &RestrictedLabelPolicy,
    diagnostics: &mut AnalysisDiagnostics,
) {
    if policy.disallow_services
        && job
            .get("services")
            .is_some_and(|v| !v.is_null() && v.as_mapping().is_none_or(|m| !m.is_empty()))
    {
        diagnostics.findings.push(finding(
            rel,
            locations.services_line(job_id),
            job_id,
            format!(
                "job `{job_id}` runs on restricted runner label `{label}` and must not declare `services`. Move the job to an unrestricted runner or remove `services`."
            ),
        ));
    }
    if policy.disallowed_action_prefixes.is_empty() {
        return;
    }
    let Some(steps) = job.get("steps").and_then(Value::as_sequence) else {
        return;
    };
    for (index, step) in steps.iter().enumerate() {
        let Some(uses) = step
            .as_mapping()
            .and_then(|s| s.get("uses"))
            .and_then(Value::as_str)
        else {
            continue;
        };
        let uses_trimmed = uses.trim();
        let lower = uses_trimmed.to_ascii_lowercase();
        if let Some(prefix) = policy
            .disallowed_action_prefixes
            .iter()
            .find(|prefix| lower.starts_with(&prefix.to_ascii_lowercase()))
        {
            diagnostics.findings.push(finding(
                rel,
                locations.step_uses_line(job_id, index),
                job_id,
                format!(
                    "job `{job_id}` runs on restricted runner label `{label}` and uses disallowed action `{uses_trimmed}` (matches prefix `{prefix}`). Move the job to an unrestricted runner or replace the action."
                ),
            ));
        }
    }
}
