use super::{finding, CompiledOptions, Unanalyzable, WorkflowJob, WorkflowLocations, WorkflowScan};
use crate::codebase::rules::github_actions_runner_policy::{
    matrix::{resolve_runs_on, RunsOn},
    policy::{check_allowed_labels, check_required_jobs, check_restricted_labels, RestrictedJobCtx},
};
use serde_yaml::Mapping;

pub(super) fn check_job(
    rel: &str,
    job_id: &str,
    job: &Mapping,
    locations: &WorkflowLocations,
    opts: &CompiledOptions,
    policy: Unanalyzable,
    out: &mut WorkflowScan,
) {
    let runs_on_line = locations.runs_on_line(job_id);
    let wj = WorkflowJob {
        workflow: out.workflow.clone(),
        job: job_id.to_string(),
    };
    if job.contains_key("<<") {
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
    let Some(runs_on) = job.get("runs-on") else {
        if !job.contains_key("uses") {
            out.unresolved_jobs.insert(wj);
            out.diagnostics.unanalyzable(
                policy,
                finding(
                    rel,
                    locations.job_line(job_id),
                    job_id,
                    format!("job `{job_id}` declares neither `runs-on` nor `uses`."),
                ),
            );
        }
        return;
    };
    let (labels, uncertainty) = match resolve_runs_on(job, runs_on) {
        RunsOn::Labels(labels) => (Some(labels), None),
        RunsOn::Array => {
            out.unresolved_jobs.insert(wj);
            let msg = format!(
                "job `{job_id}` uses a `runs-on` array; use a single runner label string so runner policy can verify it."
            );
            out.diagnostics.findings.push(finding(rel, runs_on_line, job_id, msg));
            return;
        }
        RunsOn::Partial { labels, reason } => (Some(labels), Some(reason)),
        RunsOn::Unanalyzable(reason) => (None, Some(reason)),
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
    for label in &labels {
        out.label_jobs.push((label.clone(), wj.clone(), runs_on_line));
    }
    check_allowed_labels(rel, job_id, runs_on_line, &labels, opts, &mut out.diagnostics);
    check_required_jobs(rel, &wj, runs_on_line, &labels, opts, out);
    let rctx = RestrictedJobCtx { rel, job_id, job, locations, unanalyzable: policy };
    check_restricted_labels(&rctx, &labels, opts, &mut out.diagnostics);
}
