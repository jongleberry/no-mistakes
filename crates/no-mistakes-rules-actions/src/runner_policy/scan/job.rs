use super::job_helpers::{record_exact_label_jobs, report_missing_runs_on, requires_membership};
use super::{
    finding, CompiledOptions, SuppressFn, Unanalyzable, WorkflowJob, WorkflowLocations,
    WorkflowScan,
};
use crate::runner_policy::{
    matrix::{resolve_runs_on, RunsOn},
    policy::{
        check_allowed_labels, check_required_jobs, check_restricted_labels_with_budget,
        RestrictedJobCtx,
    },
    workflow_yaml::{self, RunnerValues, MATRIX_PROJECTION_LIMIT},
};
use crate::yaml_document::Document;
use std::collections::BTreeSet;

#[derive(Copy, Clone)]
pub(super) struct JobInput<'a> {
    pub(super) rel: &'a str,
    pub(super) job_id: &'a str,
    pub(super) doc: &'a Document,
    pub(super) job: usize,
    pub(super) locations: &'a WorkflowLocations,
    pub(super) suppress: Option<SuppressFn<'a>>,
}

pub(super) fn check_job(
    input: JobInput<'_>,
    opts: &CompiledOptions,
    policy: Unanalyzable,
    out: &mut WorkflowScan,
) {
    let JobInput {
        rel,
        job_id,
        doc,
        job,
        locations,
        suppress,
    } = input;
    let runs_on_line = locations.runs_on_line(job_id);
    let wj = WorkflowJob {
        workflow: out.workflow.clone(),
        job: job_id.to_string(),
    };
    let Some(fields) = doc.mapping(job) else {
        out.unresolved_jobs.insert(wj);
        out.diagnostics.unanalyzable(
            policy,
            finding(
                rel,
                locations.job_line(job_id),
                job_id,
                format!("job `{job_id}` is not a supported YAML mapping."),
            ),
        );
        return;
    };
    let mut seen = BTreeSet::new();
    for &[key, _] in fields.as_chunks::<2>().0 {
        let Some(name @ ("runs-on" | "strategy" | "uses" | "services" | "steps")) = doc.key(key)
        else {
            continue;
        };
        if !seen.insert(name) {
            out.unresolved_jobs.insert(wj);
            let line = if doc.is_alias(job) {
                locations.job_line(job_id)
            } else {
                doc.nodes[key].line
            };
            out.diagnostics.unanalyzable(
                policy,
                finding(
                    rel,
                    line,
                    job_id,
                    format!("job `{job_id}` repeats the `{name}` key."),
                ),
            );
            return;
        }
    }
    if doc.has_merge_key(job) {
        out.unresolved_jobs.insert(wj);
        out.diagnostics.unanalyzable(
            policy,
            finding(
                rel,
                locations.job_line(job_id),
                job_id,
                format!("job `{job_id}` uses a YAML merge key that may alter runner policy."),
            ),
        );
        return;
    }
    let Some(runner) = doc.field(job, "runs-on") else {
        report_missing_runs_on(&input, wj, policy, out);
        return;
    };
    let mut dynamic_matrix = false;
    let mut fixed_detail = None;
    let resolved = match workflow_yaml::runner_values(doc, job, runner) {
        Ok(RunnerValues::Projected(job, runs_on)) => {
            let resolved = resolve_runs_on(&job, &runs_on);
            if let RunsOn::LiteralWithUncertainty { ref reason, .. } = resolved {
                dynamic_matrix = super::job_helpers::dynamic_matrix(&job);
                if dynamic_matrix {
                    fixed_detail = super::job_helpers::dynamic_matrix_detail(&job, reason);
                }
            }
            resolved
        }
        Ok(RunnerValues::LiteralWithUnknownMembership(label)) => RunsOn::LiteralWithUncertainty {
            label: label.trim().to_owned(),
            reason: MATRIX_PROJECTION_LIMIT.into(),
            membership_known: false,
        },
        Err(reason) => RunsOn::Unanalyzable(reason.into()),
    };
    let (labels, uncertainty, membership_known) = match resolved {
        RunsOn::Labels(labels) => (Some(labels), None, true),
        RunsOn::Array => {
            out.unresolved_jobs.insert(wj);
            let msg = format!(
                "job `{job_id}` uses a `runs-on` array; use a single runner label string so runner policy can verify it."
            );
            out.diagnostics
                .findings
                .push(finding(rel, runs_on_line, job_id, msg));
            return;
        }
        RunsOn::ArrayWithLabels { labels, reason } => {
            out.unresolved_jobs.insert(wj.clone());
            let msg = format!(
                "job `{job_id}` uses a `runs-on` array; use a single runner label string so runner policy can verify it."
            );
            out.diagnostics
                .findings
                .push(finding(rel, runs_on_line, job_id, msg));
            (Some(labels), reason, true)
        }
        RunsOn::Partial { labels, reason } => (Some(labels), Some(reason), true),
        RunsOn::LiteralWithUncertainty {
            label,
            reason,
            membership_known,
        } => {
            out.fixed_unresolved_labels
                .insert(wj.clone(), super::super::options::label_identity(&label));
            (
                Some(BTreeSet::from([label])),
                (requires_membership(opts, &wj, dynamic_matrix)).then_some(reason),
                membership_known,
            )
        }
        RunsOn::Unanalyzable(reason) => (None, Some(reason), false),
    };
    if let Some(reason) = uncertainty {
        out.unresolved_jobs.insert(wj.clone());
        let label = labels.as_ref().and_then(|s| s.first()).map(String::as_str);
        let fixed =
            (dynamic_matrix && !membership_known).then_some((label.unwrap_or(""), fixed_detail));
        let message = super::job_helpers::uncertainty(opts, &wj, &reason, fixed);
        out.diagnostics
            .unanalyzable(policy, finding(rel, runs_on_line, job_id, message));
    }
    let Some(labels) = labels else {
        return;
    };
    check_allowed_labels(
        rel,
        job_id,
        runs_on_line,
        &labels,
        opts,
        &mut out.diagnostics,
    );
    record_exact_label_jobs(rel, runs_on_line, &labels, membership_known, &wj, opts, out);
    check_required_jobs(rel, &wj, runs_on_line, &labels, opts, out, membership_known);
    let rctx = RestrictedJobCtx {
        rel,
        job_id,
        doc,
        job,
        locations,
        unanalyzable: policy,
    };
    check_restricted_labels_with_budget(
        &rctx,
        &labels,
        opts,
        &mut out.restricted_action_budget,
        &mut out.diagnostics,
        suppress,
    );
    out.report_restricted_action_budget(rel, policy);
}
