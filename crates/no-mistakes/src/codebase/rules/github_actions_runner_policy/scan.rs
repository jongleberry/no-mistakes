use super::locations::WorkflowLocations;
use super::options::{CompiledOptions, RequiredJobKey, WorkflowJob};
use super::{workflow_yaml, RULE_ID};
use crate::codebase::ts_source::SourceStore;
use crate::config::v2::Unanalyzable;
use no_mistakes_rule_kernel::{file_diagnostics::AnalysisDiagnostics, finding::RuleFinding};
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

mod job;
use job::check_job;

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
    let doc = match workflow_yaml::load(root, path, sources) {
        Ok(doc) => doc,
        Err(finding) => {
            out.unresolved_workflow = true;
            out.diagnostics.unanalyzable(policy, *finding);
            return out;
        }
    };
    let locations = WorkflowLocations::from_document(&doc);
    out.jobs_line = locations.jobs_line;
    let root_id = doc.roots()[0];
    if doc.mapping(root_id).is_none() {
        out.unresolved_workflow = true;
        out.diagnostics.unanalyzable(
            policy,
            finding(rel, 1, "unanalyzable", "workflow root is not a mapping.".into()),
        );
        return out;
    };
    if doc.field(root_id, "<<").is_some() {
        out.unresolved_workflow = true;
        out.diagnostics.unanalyzable(
            policy,
            finding(rel, 1, "unanalyzable", "workflow root uses a YAML merge key.".into()),
        );
    }
    let Some(jobs_id) = doc.field(root_id, "jobs") else {
        return out;
    };
    let Some(jobs) = doc.mapping(jobs_id) else {
        out.unresolved_workflow = true;
        out.diagnostics.unanalyzable(
            policy,
            finding(rel, locations.jobs_line, "unanalyzable", "`jobs` is not a mapping.".into()),
        );
        return out;
    };
    if doc.field(jobs_id, "<<").is_some() {
        out.unresolved_workflow = true;
        let msg = "`jobs` uses a YAML merge key that may supply additional jobs.".into();
        out.diagnostics
            .unanalyzable(policy, finding(rel, locations.jobs_line, "unanalyzable", msg));
    }
    // Expanding aliases can amplify a workflow. Share the limit across its jobs.
    let mut remaining = doc.nodes.len().saturating_mul(8);
    for &[key, value] in jobs.as_chunks::<2>().0 {
        let Some(job_id) = doc.scalar_or_primitive(key) else {
            continue;
        };
        if job_id == "<<" {
            continue;
        }
        let job_line = locations.job_line(job_id);
        let runs_on_line = locations.runs_on_line(job_id);
        out.job_lines.insert(job_id.to_string(), runs_on_line);
        let Some(job) = workflow_yaml::mapping(&doc, value, &mut remaining) else {
            out.unresolved_jobs.insert(WorkflowJob {
                workflow: out.workflow.clone(),
                job: job_id.to_string(),
            });
            out.diagnostics.unanalyzable(
                policy,
                finding(rel, job_line, job_id, format!("job `{job_id}` is not a supported YAML mapping.")),
            );
            continue;
        };
        check_job(rel, job_id, &job, &locations, opts, policy, &mut out);
    }
    out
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
