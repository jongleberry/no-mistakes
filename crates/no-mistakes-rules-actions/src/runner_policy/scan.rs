use super::locations::WorkflowLocations;
use super::options::{CompiledOptions, RequiredJobKey, WorkflowJob};
use super::policy::RestrictedActionBudget;
use crate::yaml_document::Document;
use no_mistakes_rule_kernel::{
    file_diagnostics::{AnalysisDiagnostics, Unanalyzable},
    finding::RuleFinding,
    suppression::SuppressedFinding,
};
use std::collections::{BTreeMap, BTreeSet};

mod diagnostic_budget;
mod job;
mod job_helpers;
mod report;
use diagnostic_budget::DiagnosticBudget;
use job::{check_job, JobInput};
pub use report::finding;

pub type SuppressFn<'a> = &'a dyn Fn(&RuleFinding, bool) -> Option<SuppressedFinding>;

pub struct WorkflowScan {
    pub workflow: String,
    pub jobs_line: usize,
    pub job_lines: BTreeMap<String, usize>,
    pub label_jobs: Vec<(String, WorkflowJob, usize)>,
    pub matched_required: BTreeSet<RequiredJobKey>,
    pub unresolved_workflow: bool,
    pub unresolved_jobs: BTreeSet<WorkflowJob>,
    pub fixed_unresolved_labels: BTreeMap<WorkflowJob, String>,
    pub restricted_action_budget: RestrictedActionBudget,
    pub diagnostics: AnalysisDiagnostics,
}

pub fn scan_loaded_workflow(
    rel: &str,
    loaded: Result<&Document, &RuleFinding>,
    opts: &CompiledOptions,
    policy: Unanalyzable,
    restricted_action_budget: RestrictedActionBudget,
    message_override: Option<&str>,
    suppress: Option<SuppressFn<'_>>,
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
    let mut diagnostic_budget = DiagnosticBudget::new(suppress, message_override);
    scan_jobs(
        rel,
        loaded,
        opts,
        policy,
        suppress,
        (&mut out, &mut diagnostic_budget),
    );
    diagnostic_budget.retain_new(&mut out.diagnostics);
    diagnostic_budget.report_overflow(rel, policy, &mut out.diagnostics);
    out
}

fn scan_jobs(
    rel: &str,
    loaded: Result<&Document, &RuleFinding>,
    opts: &CompiledOptions,
    policy: Unanalyzable,
    suppress: Option<SuppressFn<'_>>,
    (out, diagnostic_budget): (&mut WorkflowScan, &mut DiagnosticBudget<'_>),
) {
    let doc = match loaded {
        Ok(doc) => doc,
        Err(finding) => {
            out.unresolved_workflow = true;
            out.diagnostics.unanalyzable(policy, finding.clone());
            return;
        }
    };
    let locations = WorkflowLocations::from_document(doc);
    out.jobs_line = locations.jobs_line;
    let Some((root_id, root_fields)) = doc
        .roots()
        .first()
        .copied()
        .and_then(|root_id| doc.mapping(root_id).map(|fields| (root_id, fields)))
    else {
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
    if doc.has_merge_key(root_id) {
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
            finding(
                rel,
                locations.jobs_line,
                "unanalyzable",
                "`jobs` is not a mapping.".into(),
            ),
        );
        return;
    };
    if doc.has_merge_key(jobs_id) {
        out.unresolved_workflow = true;
        let msg = "`jobs` uses a YAML merge key that may supply additional jobs.".into();
        out.diagnostics.unanalyzable(
            policy,
            finding(rel, locations.jobs_line, "unanalyzable", msg),
        );
    }
    let mut seen = BTreeSet::new();
    for &[key, value] in jobs.as_chunks::<2>().0 {
        diagnostic_budget.retain_new(&mut out.diagnostics);
        let Some(workflow_job_id) = doc.scalar_or_primitive(key).filter(|name| !name.is_empty())
        else {
            out.report_workflow(
                rel,
                doc.nodes[key].line,
                "`jobs` contains an unsupported job key.",
                policy,
            );
            continue;
        };
        if doc.is_merge_key(key) {
            continue;
        }
        if !seen.insert(workflow_job_id) {
            out.report_workflow(rel, doc.nodes[key].line, "a job key is repeated.", policy);
            continue;
        }
        let runs_on_line = locations.runs_on_line(workflow_job_id);
        out.job_lines
            .insert(workflow_job_id.to_string(), runs_on_line);
        let input = JobInput {
            rel,
            job_id: workflow_job_id,
            doc,
            job: value,
            locations: &locations,
            suppress,
        };
        check_job(input, opts, policy, out);
    }
}
