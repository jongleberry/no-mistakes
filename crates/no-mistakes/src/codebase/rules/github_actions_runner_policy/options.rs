use super::RULE_ID;
use crate::codebase::rules::validate_options::checks::{invalid, nonblank, option};
use crate::config::v2::schema::RuleDef;
use anyhow::Result;
use globset::{Glob, GlobSet, GlobSetBuilder};
use serde::Deserialize;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase", deny_unknown_fields)]
pub(in crate::codebase::rules) struct Options {
    pub(crate) allowed_labels: Option<Vec<String>>,
    pub(crate) required_jobs: BTreeMap<String, String>,
    pub(crate) exact_label_jobs: BTreeMap<String, Vec<String>>,
    pub(crate) restricted_labels: BTreeMap<String, RestrictedLabelPolicy>,
    pub(crate) exclude_paths: Vec<String>,
}

#[derive(Default, Deserialize, Clone)]
#[serde(default, rename_all = "camelCase", deny_unknown_fields)]
pub(in crate::codebase::rules) struct RestrictedLabelPolicy {
    pub(crate) disallow_services: bool,
    pub(crate) disallowed_action_prefixes: Vec<String>,
}

pub(super) struct CompiledOptions {
    pub(super) allowed_labels: Option<BTreeSet<String>>,
    pub(super) required_jobs: BTreeMap<RequiredJobKey, String>,
    pub(super) exact_label_jobs: BTreeMap<String, BTreeSet<WorkflowJob>>,
    pub(super) restricted_labels: BTreeMap<String, RestrictedLabelPolicy>,
    pub(super) exclude_paths: GlobSet,
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum RequiredJobKey {
    WorkflowJob(WorkflowJob),
    AnyWorkflow(String),
}

impl RequiredJobKey {
    pub(super) fn display(&self) -> String {
        match self {
            Self::WorkflowJob(wj) => wj.display(),
            Self::AnyWorkflow(job) => job.clone(),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(super) struct WorkflowJob {
    pub(super) workflow: String,
    pub(super) job: String,
}

impl WorkflowJob {
    pub(super) fn display(&self) -> String {
        format!("{}:{}", self.workflow, self.job)
    }

    pub(super) fn rel_path(&self) -> String {
        format!(".github/workflows/{}", self.workflow)
    }
}

pub(in crate::codebase::rules) fn validate_rule(rule: &RuleDef) -> Result<()> {
    let options: Options = rule.strict_rule_options()?;
    validate_options(&options)
}

pub(super) fn compile(options: Options) -> Result<CompiledOptions> {
    validate_options(&options)?;
    let trim = |s: String| s.trim().to_string();
    let allowed_labels = options.allowed_labels.map(|ls| ls.into_iter().map(trim).collect());
    let required_jobs = options
        .required_jobs
        .into_iter()
        .map(|(k, l)| (parse_required_job_key(&k).expect("validated requiredJobs key"), trim(l)))
        .collect();
    let exact_label_jobs = options
        .exact_label_jobs
        .into_iter()
        .map(|(l, es)| {
            let jobs = es.into_iter().map(|e| parse_workflow_job(&e).expect("validated")).collect();
            (trim(l), jobs)
        })
        .collect();
    let restricted_labels = options
        .restricted_labels
        .into_iter()
        .map(|(l, mut p)| {
            p.disallowed_action_prefixes = p.disallowed_action_prefixes.into_iter().map(trim).collect();
            (trim(l), p)
        })
        .collect();
    let mut builder = GlobSetBuilder::new();
    for pattern in &options.exclude_paths {
        builder.add(Glob::new(pattern)?);
    }
    Ok(CompiledOptions {
        allowed_labels,
        required_jobs,
        exact_label_jobs,
        restricted_labels,
        exclude_paths: builder.build()?,
    })
}

fn validate_options(options: &Options) -> Result<()> {
    if let Some(labels) = &options.allowed_labels {
        if labels.is_empty() {
            let msg = "must list at least one runner label when specified";
            return Err(invalid(RULE_ID, option("allowedLabels"), msg));
        }
        for (index, label) in labels.iter().enumerate() {
            nonblank(RULE_ID, option("allowedLabels").index(index), label)?;
        }
    }
    let mut seen_required: BTreeMap<RequiredJobKey, &str> = BTreeMap::new();
    for (key, label) in &options.required_jobs {
        let Some(parsed) = parse_required_job_key(key) else {
            let msg = "must be a non-empty job ID or `<workflow-file>:<job-id>` (such as `ci.yml:test`)";
            return Err(invalid(RULE_ID, option("requiredJobs").key(key), msg));
        };
        nonblank(RULE_ID, option("requiredJobs").key(key), label)?;
        let trimmed = label.trim();
        if let Some(prev) = seen_required.insert(parsed, trimmed).filter(|p| *p != trimmed) {
            let msg = format!("conflicts with another selector for the same job (`{prev}` vs `{trimmed}`)");
            return Err(invalid(RULE_ID, option("requiredJobs").key(key), msg));
        }
    }
    let mut seen_exact: BTreeMap<String, &str> = BTreeMap::new();
    for (label, entries) in &options.exact_label_jobs {
        check_unique_label(&mut seen_exact, "exactLabelJobs", label)?;
        for (index, entry) in entries.iter().enumerate() {
            if parse_workflow_job(entry).is_none() {
                let msg = "must select a job as `<workflow-file>:<job-id>` (such as `ci.yml:test`)";
                return Err(invalid(RULE_ID, option("exactLabelJobs").key(label).index(index), msg));
            }
        }
    }
    let mut seen_restricted: BTreeMap<String, &str> = BTreeMap::new();
    for (label, policy) in &options.restricted_labels {
        check_unique_label(&mut seen_restricted, "restrictedLabels", label)?;
        for (index, prefix) in policy.disallowed_action_prefixes.iter().enumerate() {
            let path = option("restrictedLabels").key(label).key("disallowedActionPrefixes");
            nonblank(RULE_ID, path.index(index), prefix)?;
        }
    }
    for (index, pattern) in options.exclude_paths.iter().enumerate() {
        Glob::new(pattern)
            .map_err(|error| invalid(RULE_ID, option("excludePaths").index(index), error))?;
    }
    Ok(())
}

fn check_unique_label<'a>(
    seen: &mut BTreeMap<String, &'a str>,
    opt: &str,
    label: &'a str,
) -> Result<()> {
    nonblank(RULE_ID, option(opt), label)?;
    if let Some(prev) = seen.insert(label.trim().to_ascii_lowercase(), label) {
        return Err(invalid(
            RULE_ID,
            option(opt).key(label),
            format!("conflicts with `{prev}` (same normalized runner label)"),
        ));
    }
    Ok(())
}

pub(super) fn parse_workflow_job(raw: &str) -> Option<WorkflowJob> {
    let trimmed = raw.trim();
    let (wf, job) = trimmed.split_once(':')?;
    let wf = wf.trim();
    let wf = wf.strip_prefix("./").unwrap_or(wf);
    let wf = wf.strip_prefix(".github/workflows/").unwrap_or(wf);
    let job = job.trim();
    (!wf.is_empty() && !wf.contains('/') && !job.is_empty()).then(|| WorkflowJob {
        workflow: wf.to_string(),
        job: job.to_string(),
    })
}

fn parse_required_job_key(raw: &str) -> Option<RequiredJobKey> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        None
    } else if trimmed.contains(':') {
        parse_workflow_job(trimmed).map(RequiredJobKey::WorkflowJob)
    } else {
        Some(RequiredJobKey::AnyWorkflow(trimmed.to_string()))
    }
}

#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
mod tests;
