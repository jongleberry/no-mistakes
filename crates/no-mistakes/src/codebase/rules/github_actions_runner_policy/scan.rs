use super::locations::WorkflowLocations;
use super::options::{CompiledOptions, RequiredJobKey, WorkflowJob};
use super::policy::RestrictedActionBudget;
use super::{workflow_yaml, RULE_ID};
use crate::codebase::ts_source::SourceStore;
use crate::config::v2::Unanalyzable;
use no_mistakes_rule_kernel::{file_diagnostics::AnalysisDiagnostics, finding::RuleFinding};
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

mod diagnostic_budget;
mod job;
use diagnostic_budget::DiagnosticBudget;
use job::{check_job, JobInput};

pub(super) struct WorkflowScan {
    pub(super) workflow: String,
    pub(super) jobs_line: usize,
    pub(super) job_lines: BTreeMap<String, usize>,
    pub(super) label_jobs: Vec<(String, WorkflowJob, usize)>,
    pub(super) matched_required: BTreeSet<RequiredJobKey>,
    pub(super) unresolved_workflow: bool,
    pub(super) unresolved_jobs: BTreeSet<WorkflowJob>,
    pub(super) restricted_action_budget: RestrictedActionBudget,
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
    scan_workflow_with_budget(
        root,
        path,
        rel,
        sources,
        opts,
        policy,
        RestrictedActionBudget::default(),
    )
}

pub(super) fn scan_workflow_with_budget(
    root: &Path,
    path: &Path,
    rel: &str,
    sources: &SourceStore,
    opts: &CompiledOptions,
    policy: Unanalyzable,
    restricted_action_budget: RestrictedActionBudget,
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
        restricted_action_budget,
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
    let Some(root_fields) = doc.mapping(root_id) else {
        out.report_workflow(rel, 1, "workflow root is not a mapping.", policy);
        return out;
    };
    let mut seen = BTreeSet::new();
    for &[key, _] in root_fields.as_chunks::<2>().0 {
        if let Some(name) = doc.scalar_or_primitive(key) {
            if !seen.insert(name) {
                let detail = format!("workflow root repeats the `{name}` key.");
                out.report_workflow(rel, doc.nodes[key].line, &detail, policy);
                return out;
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
    let mut diagnostic_budget = DiagnosticBudget::default();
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
        let input = JobInput { rel, job_id, doc: &doc, job: value, locations: &locations };
        check_job(input, opts, policy, &mut out);
    }
    diagnostic_budget.retain_new(&mut out.diagnostics);
    diagnostic_budget.report_overflow(rel, policy, &mut out.diagnostics);
    out
}

impl WorkflowScan {
    pub(super) fn report_restricted_action_budget(&mut self, rel: &str, policy: Unanalyzable) {
        if !self.restricted_action_budget.exhausted()
            || !self.restricted_action_budget.mark_incomplete_reported()
        {
            return;
        }
        let detail = if self.restricted_action_budget.dropped_known_action() {
            "a known disallowed action was omitted after the per-workflow diagnostic limit; remaining actions were not checked."
        } else {
            "restricted action checks reached their per-workflow work or diagnostic limit; remaining actions were not checked."
        };
        let finding = finding(rel, 0, "unanalyzable", detail.into());
        if self.restricted_action_budget.dropped_known_action() {
            self.diagnostics.findings.push(finding);
        } else {
            self.diagnostics.unanalyzable(policy, finding);
        }
    }

    fn report_workflow(&mut self, rel: &str, line: usize, detail: &str, policy: Unanalyzable) {
        self.unresolved_workflow = true;
        self.diagnostics.unanalyzable(policy, finding(rel, line, "unanalyzable", detail.into()));
    }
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
