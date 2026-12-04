use super::locations::WorkflowLocations;
use super::options::{CompiledOptions, RequiredJobKey, WorkflowJob};
use super::policy::RestrictedActionBudget;
use super::workflow_yaml;
use crate::codebase::ts_source::SourceStore;
use crate::config::v2::Unanalyzable;
use no_mistakes_rule_kernel::file_diagnostics::AnalysisDiagnostics;
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

mod diagnostic_budget;
mod job;
mod report;
use diagnostic_budget::DiagnosticBudget;
pub(in crate::codebase::rules::github_actions_runner_policy) use report::classify_suppression;
pub(super) use report::finding;
use job::{check_job, JobInput};

pub(super) struct WorkflowScan {
    pub(super) workflow: String,
    pub(super) jobs_line: usize,
    pub(super) job_lines: BTreeMap<String, usize>,
    pub(super) label_jobs: Vec<(String, WorkflowJob, usize)>,
    pub(super) matched_required: BTreeSet<RequiredJobKey>,
    pub(super) unresolved_workflow: bool,
    pub(super) unresolved_jobs: BTreeSet<WorkflowJob>,
    pub(super) fixed_unresolved_labels: BTreeMap<WorkflowJob, String>,
    pub(super) restricted_action_budget: RestrictedActionBudget,
    pub(super) diagnostics: AnalysisDiagnostics,
}

#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
pub(super) fn scan_workflow(
    root: &Path,
    path: &Path,
    rel: &str,
    sources: &SourceStore,
    opts: &CompiledOptions,
    policy: Unanalyzable,
) -> WorkflowScan {
    scan_workflow_with_message(root, path, rel, sources, opts, policy, None)
}

pub(super) fn scan_workflow_with_message(
    root: &Path,
    path: &Path,
    rel: &str,
    sources: &SourceStore,
    opts: &CompiledOptions,
    policy: Unanalyzable,
    message_override: Option<&str>,
) -> WorkflowScan {
    scan_workflow_with_budget_and_message(
        root,
        path,
        rel,
        sources,
        opts,
        policy,
        (RestrictedActionBudget::default(), message_override),
    )
}

#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
pub(super) fn scan_workflow_with_budget(
    root: &Path,
    path: &Path,
    rel: &str,
    sources: &SourceStore,
    opts: &CompiledOptions,
    policy: Unanalyzable,
    restricted_action_budget: RestrictedActionBudget,
) -> WorkflowScan {
    scan_workflow_with_budget_and_message(
        root,
        path,
        rel,
        sources,
        opts,
        policy,
        (restricted_action_budget, None),
    )
}

fn scan_workflow_with_budget_and_message(
    root: &Path,
    path: &Path,
    rel: &str,
    sources: &SourceStore,
    opts: &CompiledOptions,
    policy: Unanalyzable,
    (restricted_action_budget, message_override): (RestrictedActionBudget, Option<&str>),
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
        fixed_unresolved_labels: BTreeMap::new(),
        restricted_action_budget,
        diagnostics: AnalysisDiagnostics::default(),
    };
    let mut diagnostic_budget = DiagnosticBudget::new(root, sources, message_override);
    scan_jobs(root, path, rel, sources, opts, policy, (&mut out, &mut diagnostic_budget));
    diagnostic_budget.retain_new(&mut out.diagnostics);
    diagnostic_budget.report_overflow(rel, policy, &mut out.diagnostics);
    out
}

fn scan_jobs(
    root: &Path,
    path: &Path,
    rel: &str,
    sources: &SourceStore,
    opts: &CompiledOptions,
    policy: Unanalyzable,
    (out, diagnostic_budget): (&mut WorkflowScan, &mut DiagnosticBudget<'_>),
) {
    let doc = match workflow_yaml::load(root, path, sources) {
        Ok(doc) => doc,
        Err(finding) => {
            out.unresolved_workflow = true;
            out.diagnostics.unanalyzable(policy, *finding);
            return;
        }
    };
    let locations = WorkflowLocations::from_document(&doc);
    out.jobs_line = locations.jobs_line;
    let root_id = doc.roots()[0];
    let Some(root_fields) = doc.mapping(root_id) else {
        out.report_workflow(rel, 1, "workflow root is not a mapping.", policy);
        return;
    };
    let mut seen = BTreeSet::new();
    for &[key, _] in root_fields.as_chunks::<2>().0 {
        if let Some(name) = doc.scalar_or_primitive(key) {
            if !seen.insert(name) {
                let detail = format!("workflow root repeats the `{name}` key.");
                out.report_workflow(rel, doc.nodes[key].line, &detail, policy);
                return;
            }
        }
    }
    if seen.contains("<<") {
        out.report_workflow(rel, 1, "workflow root uses a YAML merge key.", policy);
    }
    let Some(jobs_id) = doc.field(root_id, "jobs") else {
        if !out.unresolved_workflow {
            out.report_workflow(rel, 1, "workflow does not declare `jobs`.", policy);
        }
        return;
    };
    let Some(jobs) = doc.mapping(jobs_id) else {
        out.unresolved_workflow = true;
        out.diagnostics.unanalyzable(
            policy,
            finding(rel, locations.jobs_line, "unanalyzable", "`jobs` is not a mapping.".into()),
        );
        return;
    };
    if doc.field(jobs_id, "<<").is_some() {
        out.unresolved_workflow = true;
        let msg = "`jobs` uses a YAML merge key that may supply additional jobs.".into();
        out.diagnostics
            .unanalyzable(policy, finding(rel, locations.jobs_line, "unanalyzable", msg));
    }
    let mut seen = BTreeSet::new();
    for &[key, value] in jobs.as_chunks::<2>().0 {
        diagnostic_budget.retain_new(&mut out.diagnostics);
        let Some(job_id) = doc.scalar_or_primitive(key).filter(|name| !name.is_empty()) else {
            out.report_workflow(rel, doc.nodes[key].line, "`jobs` contains an unsupported job key.", policy);
            continue;
        };
        if job_id == "<<" {
            continue;
        }
        if !seen.insert(job_id) {
            out.report_workflow(rel, doc.nodes[key].line, "a job key is repeated.", policy);
            continue;
        }
        let runs_on_line = locations.runs_on_line(job_id);
        out.job_lines.insert(job_id.to_string(), runs_on_line);
        let input = JobInput { root, sources, rel, job_id, doc: &doc, job: value, locations: &locations };
        check_job(input, opts, policy, out);
    }
}

#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
mod tests;
