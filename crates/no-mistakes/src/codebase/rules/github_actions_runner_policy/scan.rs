use super::locations::WorkflowLocations;
use super::matrix::{resolve_runs_on, RunsOn};
use super::options::{CompiledOptions, RequiredJobKey, WorkflowJob};
use super::policy::{
    check_allowed_labels, check_required_jobs, check_restricted_labels, RestrictedJobCtx,
};
use super::RULE_ID;
use crate::codebase::rules::github_actions_workflow_files::{parse_yaml, read_workflow_source};
use crate::codebase::ts_source::SourceStore;
use crate::config::v2::Unanalyzable;
use no_mistakes_rule_kernel::{file_diagnostics::AnalysisDiagnostics, finding::RuleFinding};
use serde_yaml::{Mapping, Value};
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

pub(super) struct WorkflowScan {
    pub(super) workflow: String,
    pub(super) jobs_line: usize,
    pub(super) job_lines: BTreeMap<String, usize>,
    pub(super) label_jobs: Vec<(String, WorkflowJob, usize)>,
    pub(super) matched_required: BTreeSet<RequiredJobKey>,
    pub(super) unresolved_workflow: bool,
    pub(super) unresolved_jobs: BTreeSet<WorkflowJob>,
    pub(super) diagnostics: AnalysisDiagnostics,
}

pub(super) fn scan_workflow(
    root: &Path,
    path: &Path,
    rel: &str,
    sources: &SourceStore,
    opts: &CompiledOptions,
    policy: Unanalyzable,
) -> WorkflowScan {
    let workflow = rel
        .strip_prefix(".github/workflows/")
        .unwrap_or(rel)
        .to_string();
    let mut out = WorkflowScan {
        workflow,
        jobs_line: 1,
        job_lines: BTreeMap::new(),
        label_jobs: Vec::new(),
        matched_required: BTreeSet::new(),
        unresolved_workflow: false,
        unresolved_jobs: BTreeSet::new(),
        diagnostics: AnalysisDiagnostics::default(),
    };
    let loaded = read_workflow_source(root, path, sources, RULE_ID).and_then(|source| {
        parse_yaml(root, path, sources, &source, RULE_ID, true).map(|value| (source, value))
    });
    let (source, doc) = match loaded {
        Ok(loaded) => loaded,
        Err(finding) => {
            out.unresolved_workflow = true;
            out.diagnostics.unanalyzable(policy, *finding);
            return out;
        }
    };
    let locations = WorkflowLocations::collect(&source);
    out.jobs_line = locations.jobs_line;
    let Some(root_map) = doc.as_mapping() else {
        out.unresolved_workflow = true;
        out.diagnostics.unanalyzable(
            policy,
            finding(rel, 1, "unanalyzable", "workflow root is not a mapping.".into()),
        );
        return out;
    };
    if root_map.contains_key("<<") {
        out.unresolved_workflow = true;
        out.diagnostics.unanalyzable(
            policy,
            finding(rel, 1, "unanalyzable", "workflow root uses a YAML merge key.".into()),
        );
    }
    let Some(jobs) = root_map.get("jobs").and_then(Value::as_mapping) else {
        return out;
    };
    if jobs.contains_key("<<") {
        out.unresolved_workflow = true;
        let msg = "`jobs` uses a YAML merge key that may supply additional jobs.".into();
        out.diagnostics
            .unanalyzable(policy, finding(rel, locations.jobs_line, "unanalyzable", msg));
    }
    for (key, value) in jobs {
        let Some(job_id) = key.as_str() else {
            continue;
        };
        if job_id == "<<" {
            continue;
        }
        let job_line = locations.job_line(job_id);
        let runs_on_line = locations.runs_on_line(job_id);
        out.job_lines.insert(job_id.to_string(), runs_on_line);
        let Some(job) = value.as_mapping() else {
            out.unresolved_jobs.insert(WorkflowJob {
                workflow: out.workflow.clone(),
                job: job_id.to_string(),
            });
            out.diagnostics.unanalyzable(
                policy,
                finding(rel, job_line, job_id, format!("job `{job_id}` is not a mapping.")),
            );
            continue;
        };
        check_job(rel, job_id, job, &locations, opts, policy, &mut out);
    }
    out
}

fn check_job(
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
    let labels = match resolve_runs_on(job, runs_on) {
        RunsOn::Labels(labels) => labels,
        RunsOn::Array => {
            out.unresolved_jobs.insert(wj);
            let msg = format!(
                "job `{job_id}` uses a `runs-on` array; use a single runner label string so runner policy can verify it."
            );
            out.diagnostics.findings.push(finding(rel, runs_on_line, job_id, msg));
            return;
        }
        RunsOn::Unanalyzable(reason) => {
            out.unresolved_jobs.insert(wj);
            out.diagnostics.unanalyzable(
                policy,
                finding(
                    rel,
                    runs_on_line,
                    job_id,
                    format!("cannot verify runner label for job `{job_id}` ({reason})."),
                ),
            );
            return;
        }
    };
    for label in &labels {
        out.label_jobs.push((label.clone(), wj.clone(), runs_on_line));
    }
    check_allowed_labels(rel, job_id, runs_on_line, &labels, opts, &mut out.diagnostics);
    check_required_jobs(rel, &wj, runs_on_line, &labels, opts, out);
    let rctx = RestrictedJobCtx { rel, job_id, job, locations, unanalyzable: policy };
    check_restricted_labels(&rctx, &labels, opts, &mut out.diagnostics);
}

pub(super) fn finding(rel: &str, line: usize, target: &str, detail: String) -> RuleFinding {
    RuleFinding {
        causes: Vec::new(),
        rule: RULE_ID.into(),
        file: rel.into(),
        line,
        message: format!("{rel}:{line}: {detail}"),
        import: None,
        target: Some(target.into()),
    }
}

#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
mod tests;
