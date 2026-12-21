use super::options::{label_identity, CompiledOptions, RequiredJobKey, WorkflowJob};
use super::scan::finding;
use no_mistakes_rule_kernel::file_diagnostics::AnalysisDiagnostics;
use std::collections::{BTreeMap, BTreeSet};

pub struct UnresolvedContext<'a> {
    pub workflows: &'a BTreeSet<String>,
    pub excluded_workflows: &'a BTreeSet<String>,
    out_of_scope_workflows: &'a BTreeSet<String>,
    jobs: &'a BTreeSet<WorkflowJob>,
    job_names: BTreeSet<&'a str>,
}

impl<'a> UnresolvedContext<'a> {
    pub fn new(
        workflows: &'a BTreeSet<String>,
        excluded_workflows: &'a BTreeSet<String>,
        out_of_scope_workflows: &'a BTreeSet<String>,
        jobs: &'a BTreeSet<WorkflowJob>,
    ) -> Self {
        Self {
            workflows,
            excluded_workflows,
            out_of_scope_workflows,
            jobs,
            job_names: jobs.iter().map(|item| item.job.as_str()).collect(),
        }
    }

    fn is_out_of_scope(&self, workflow: &str) -> bool {
        self.out_of_scope_workflows.contains(workflow)
    }

    fn covers_workflow_job(&self, wj: &WorkflowJob) -> bool {
        self.workflows.contains(&wj.workflow)
            || self.excluded_workflows.contains(&wj.workflow)
            || self.jobs.contains(wj)
    }

    fn covers_required(&self, key: &RequiredJobKey) -> bool {
        match key {
            RequiredJobKey::WorkflowJob(wj) => self.covers_workflow_job(wj),
            RequiredJobKey::AnyWorkflow(job) => {
                !self.workflows.is_empty()
                    || !self.excluded_workflows.is_empty()
                    || self.job_names.contains(job.as_str())
            }
        }
    }
}

pub fn check_missing_required(
    opts: &CompiledOptions,
    matched: &BTreeSet<RequiredJobKey>,
    jobs_lines: &BTreeMap<String, usize>,
    unresolved: &UnresolvedContext<'_>,
    app: &mut AnalysisDiagnostics,
) {
    for (key, label) in &opts.required_jobs {
        if matched.contains(key) || unresolved.covers_required(key) {
            continue;
        }
        if let RequiredJobKey::WorkflowJob(wj) = key {
            if opts.exclude_paths.is_match(wj.rel_path().as_str())
                || unresolved.is_out_of_scope(&wj.workflow)
            {
                continue;
            }
        }
        let (rel, line, target) = match key {
            RequiredJobKey::WorkflowJob(wj) => (
                wj.rel_path(),
                jobs_lines.get(&wj.workflow).copied().unwrap_or(1),
                wj.job.as_str(),
            ),
            RequiredJobKey::AnyWorkflow(job) => (".github/workflows".to_string(), 1, job.as_str()),
        };
        app.findings.push(finding(
            &rel,
            line,
            target,
            format!(
                "required job `{}` (expected on `{label}`) was not found with a static `runs-on` label.",
                key.display()
            ),
        ));
    }
}

pub fn check_exact_label_jobs(
    opts: &CompiledOptions,
    actual_by_label: &BTreeMap<String, BTreeMap<WorkflowJob, usize>>,
    fixed_unresolved_labels: &BTreeMap<WorkflowJob, String>,
    job_lines: &BTreeMap<WorkflowJob, usize>,
    workflow_lines: &BTreeMap<String, usize>,
    unresolved: &UnresolvedContext<'_>,
    app: &mut AnalysisDiagnostics,
) {
    for (label, expected) in &opts.exact_label_jobs {
        let identity = label_identity(label);
        let actual = actual_by_label.get(&identity);
        let expected_desc = if expected.is_empty() {
            "no jobs".to_string()
        } else {
            expected
                .iter()
                .map(WorkflowJob::display)
                .collect::<Vec<_>>()
                .join(", ")
        };
        if let Some(actual_map) = actual {
            for (wj, &line) in actual_map {
                if !expected.contains(wj) {
                    app.findings.push(finding(
                        &wj.rel_path(),
                        line,
                        &wj.job,
                        format!(
                            "job `{}` runs on `{label}`, which is restricted by exactLabelJobs to {expected_desc}. Move the job to another allowed runner label or update exactLabelJobs.",
                            wj.display()
                        ),
                    ));
                }
            }
        }
        for wj in expected {
            if actual.is_some_and(|map| map.contains_key(wj))
                || (unresolved.covers_workflow_job(wj)
                    && fixed_unresolved_labels
                        .get(wj)
                        .is_none_or(|fixed| *fixed == identity))
                || opts.exclude_paths.is_match(wj.rel_path().as_str())
                || unresolved.is_out_of_scope(&wj.workflow)
            {
                continue;
            }
            let line = job_lines
                .get(wj)
                .copied()
                .or_else(|| workflow_lines.get(&wj.workflow).copied())
                .unwrap_or(1);
            app.findings.push(finding(
                &wj.rel_path(),
                line,
                &wj.job,
                format!(
                    "exactLabelJobs expects `{}` to run on `{label}`, but it does not. Assign `runs-on: {label}` or update exactLabelJobs.",
                    wj.display()
                ),
            ));
        }
    }
}

#[cfg(test)]
mod tests;
