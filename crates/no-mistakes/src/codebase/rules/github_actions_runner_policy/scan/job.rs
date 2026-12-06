use super::{finding, CompiledOptions, Unanalyzable, WorkflowJob, WorkflowLocations, WorkflowScan};
use crate::codebase::ts_source::SourceStore;
use crate::codebase::rules::github_actions_runner_policy::{
    matrix::{resolve_runs_on, RunsOn},
    workflow_yaml::{self, RunnerValues, MATRIX_PROJECTION_LIMIT},
    policy::{check_allowed_labels, check_required_jobs, check_restricted_labels_with_budget, RestrictedJobCtx},
};
use crate::codebase::yaml_document::Document;
use std::collections::BTreeSet;
use crate::codebase::rules::github_actions_workflow_files::reusable_reference::{
    canonical_local_or_repo_call_target, canonical_remote_call_target,
};

pub(super) struct JobInput<'a> {
    pub(super) root: &'a std::path::Path,
    pub(super) sources: &'a SourceStore,
    pub(super) rel: &'a str,
    pub(super) job_id: &'a str,
    pub(super) doc: &'a Document,
    pub(super) job: usize,
    pub(super) locations: &'a WorkflowLocations,
}

pub(super) fn check_job(
    input: JobInput<'_>,
    opts: &CompiledOptions,
    policy: Unanalyzable,
    out: &mut WorkflowScan,
) {
    let JobInput { root, sources, rel, job_id, doc, job, locations } = input;
    let runs_on_line = locations.runs_on_line(job_id);
    let wj = WorkflowJob {
        workflow: out.workflow.clone(),
        job: job_id.to_string(),
    };
    let Some(fields) = doc.mapping(job) else {
        out.unresolved_jobs.insert(wj);
        out.diagnostics.unanalyzable(
            policy,
            finding(rel, locations.job_line(job_id), job_id, format!("job `{job_id}` is not a supported YAML mapping.")),
        );
        return;
    };
    let mut seen = BTreeSet::new();
    for &[key, _] in fields.as_chunks::<2>().0 {
        let Some(name @ ("runs-on" | "strategy" | "uses" | "services" | "steps")) = doc.key(key) else {
            continue;
        };
        if !seen.insert(name) {
            out.unresolved_jobs.insert(wj);
            let line = if doc.is_alias(job) { locations.job_line(job_id) } else { doc.nodes[key].line };
            out.diagnostics.unanalyzable(
                policy,
                finding(rel, line, job_id, format!("job `{job_id}` repeats the `{name}` key.")),
            );
            return;
        }
    }
    if doc.field(job, "<<").is_some() {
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
        let uses = doc.field(job, "uses");
        let callable = uses.and_then(|id| doc.scalar(id)).is_some_and(reusable_reference);
        if !callable {
            let line = locations.job_line(job_id);
            let detail = if uses.is_some() {
                format!("job `{job_id}` has no `runs-on` and its `uses` is not a static workflow reference.")
            } else {
                format!("job `{job_id}` declares neither `runs-on` nor `uses`.")
            };
            out.unresolved_jobs.insert(wj);
            out.diagnostics.unanalyzable(
                policy,
                finding(rel, line, job_id, detail),
            );
        }
        return;
    };
    let resolved = match workflow_yaml::runner_values(doc, job, runner) {
        Ok(RunnerValues::Projected(job, runs_on)) => resolve_runs_on(&job, &runs_on),
        Ok(RunnerValues::LiteralWithUnknownMembership(label)) => RunsOn::LiteralWithUnknownMembership {
            label: label.trim().to_owned(),
            reason: MATRIX_PROJECTION_LIMIT.into(),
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
            out.diagnostics.findings.push(finding(rel, runs_on_line, job_id, msg));
            return;
        }
        RunsOn::ArrayWithLabels { labels, reason } => {
            out.unresolved_jobs.insert(wj.clone());
            let msg = format!(
                "job `{job_id}` uses a `runs-on` array; use a single runner label string so runner policy can verify it."
            );
            out.diagnostics.findings.push(finding(rel, runs_on_line, job_id, msg));
            (Some(labels), reason, true)
        }
        RunsOn::Partial { labels, reason } => (Some(labels), Some(reason), true),
        RunsOn::LiteralWithUnknownMembership { label, reason } => {
            out.fixed_unresolved_labels.insert(wj.clone(), super::super::options::label_identity(&label));
            (Some(BTreeSet::from([label])), Some(reason), false)
        }
        RunsOn::Unanalyzable(reason) => (None, Some(reason), false),
    };
    if let Some(reason) = uncertainty {
        out.unresolved_jobs.insert(wj.clone());
        out.diagnostics.unanalyzable(
            policy,
            finding(
                rel,
                runs_on_line,
                job_id,
                format!("cannot verify runner label for job `{job_id}` ({reason})."),
            ),
        );
    }
    let Some(labels) = labels else {
        return;
    };
    check_allowed_labels(rel, job_id, runs_on_line, &labels, opts, &mut out.diagnostics);
    for label in &labels {
        let Some(configured) = opts.exact_label_index.get(&super::super::options::label_identity(label)) else {
            continue;
        };
        if membership_known {
            out.label_jobs.push((configured.clone(), wj.clone(), runs_on_line));
        } else if !opts.exact_label_jobs[configured].contains(&wj) {
            out.diagnostics.findings.push(finding(
                rel,
                runs_on_line,
                job_id,
                format!(
                    "job `{}` runs on `{configured}`, which is restricted by exactLabelJobs. Move the job to another allowed runner label or update exactLabelJobs.",
                    wj.display()
                ),
            ));
        }
    }
    check_required_jobs(rel, &wj, runs_on_line, &labels, opts, out, membership_known);
    let rctx = RestrictedJobCtx { rel, job_id, doc, job, locations, unanalyzable: policy };
    check_restricted_labels_with_budget(
        &rctx,
        &labels,
        opts,
        &mut out.restricted_action_budget,
        &mut out.diagnostics,
        root,
        sources,
    );
    out.report_restricted_action_budget(rel, policy);
}

fn reusable_reference(value: &str) -> bool {
    let value = value.trim();
    !value.contains("${{")
        && !value.chars().any(char::is_whitespace)
        && (canonical_remote_call_target(value)
            || (!value.contains('@') && canonical_local_or_repo_call_target(value)))
}
