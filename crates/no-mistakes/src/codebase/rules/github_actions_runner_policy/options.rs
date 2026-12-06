use super::RULE_ID;
use crate::config::v2::schema::RuleDef;
use anyhow::Result;
use globset::{Glob, GlobSet, GlobSetBuilder};
use serde::Deserialize;
use std::collections::{BTreeMap, BTreeSet};

#[path = "options_validate.rs"]
mod validate;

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
    pub(super) exact_label_index: BTreeMap<String, String>,
    pub(super) restricted_labels: BTreeMap<String, RestrictedLabelPolicy>,
    pub(super) restricted_label_index: BTreeMap<String, String>,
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
    validate::validate_options(&options)
}

pub(super) fn compile(options: Options) -> Result<CompiledOptions> {
    validate::validate_options(&options)?;
    let trim = |s: String| s.trim().to_string();
    let allowed_labels = options.allowed_labels.map(|ls| ls.into_iter().map(trim).collect());
    let required_jobs = options
        .required_jobs
        .into_iter()
        .map(|(k, l)| (parse_required_job_key(&k).expect("validated requiredJobs key"), trim(l)))
        .collect();
    let exact_label_index = options
        .exact_label_jobs
        .keys()
        .map(|label| (label_identity(label.trim()), label.trim().to_string()))
        .collect();
    let exact_label_jobs = options
        .exact_label_jobs
        .into_iter()
        .map(|(l, es)| {
            let jobs = es.into_iter().map(|e| parse_workflow_job(&e).expect("validated")).collect();
            (trim(l), jobs)
        })
        .collect();
    let restricted_labels: BTreeMap<String, RestrictedLabelPolicy> = options
        .restricted_labels
        .into_iter()
        .map(|(l, mut p)| {
            p.disallowed_action_prefixes = p.disallowed_action_prefixes.into_iter().map(trim).collect();
            (trim(l), p)
        })
        .collect();
    let restricted_label_index = restricted_labels
        .keys()
        .map(|label| (label_identity(label), label.clone()))
        .collect();
    let mut builder = GlobSetBuilder::new();
    for pattern in &options.exclude_paths {
        builder.add(Glob::new(pattern)?);
    }
    Ok(CompiledOptions {
        allowed_labels,
        required_jobs,
        exact_label_jobs,
        exact_label_index,
        restricted_labels,
        restricted_label_index,
        exclude_paths: builder.build()?,
    })
}

pub(in crate::codebase::rules::github_actions_runner_policy) fn label_identity(label: &str) -> String {
    if label.is_ascii() {
        return label.to_ascii_uppercase();
    }
    label.chars().map(ordinal_uppercase).collect()
}

pub(super) fn ordinal_uppercase(value: char) -> char {
    // UnicodeData simple uppercase for Greek iota-subscript letters differs from full uppercase.
    match value {
        '\u{1f80}'..='\u{1f87}' | '\u{1f90}'..='\u{1f97}' | '\u{1fa0}'..='\u{1fa7}' => {
            return char::from_u32(u32::from(value) + 8).expect("Greek uppercase scalar");
        }
        '\u{1fb3}' => return '\u{1fbc}',
        '\u{1fc3}' => return '\u{1fcc}',
        '\u{1ff3}' => return '\u{1ffc}',
        _ => {}
    }
    let mut uppercase = value.to_uppercase();
    let first = uppercase.next().expect("uppercase has at least one scalar");
    if uppercase.next().is_some() || (!value.is_ascii() && first.is_ascii()) {
        value
    } else {
        first
    }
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

pub(crate) fn compile_exclude_paths(rule: &RuleDef) -> Result<GlobSet> {
    Ok(compile(rule.strict_rule_options()?)?.exclude_paths)
}

#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
mod tests;
