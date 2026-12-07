use super::RULE_ID;
use anyhow::Result;
use globset::{Glob, GlobSet, GlobSetBuilder};
use serde::Deserialize;
use std::collections::{BTreeMap, BTreeSet};

#[path = "options_validate.rs"]
mod validate;
pub use validate::validate_options;

#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase", deny_unknown_fields)]
pub struct Options {
    pub allowed_labels: Option<Vec<String>>,
    pub required_jobs: BTreeMap<String, String>,
    pub exact_label_jobs: BTreeMap<String, Vec<String>>,
    pub restricted_labels: BTreeMap<String, RestrictedLabelPolicy>,
    pub exclude_paths: Vec<String>,
}

#[derive(Default, Deserialize, Clone)]
#[serde(default, rename_all = "camelCase", deny_unknown_fields)]
pub struct RestrictedLabelPolicy {
    pub disallow_services: bool,
    pub disallowed_action_prefixes: Vec<String>,
}

pub struct CompiledOptions {
    pub allowed_labels: Option<BTreeSet<String>>,
    pub required_jobs: BTreeMap<RequiredJobKey, String>,
    pub exact_label_jobs: BTreeMap<String, BTreeSet<WorkflowJob>>,
    pub exact_label_index: BTreeMap<String, String>,
    pub restricted_labels: BTreeMap<String, RestrictedLabelPolicy>,
    pub restricted_label_index: BTreeMap<String, String>,
    pub exclude_paths: GlobSet,
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum RequiredJobKey {
    WorkflowJob(WorkflowJob),
    AnyWorkflow(String),
}

impl RequiredJobKey {
    pub fn display(&self) -> String {
        match self {
            Self::WorkflowJob(wj) => wj.display(),
            Self::AnyWorkflow(job) => job.clone(),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct WorkflowJob {
    pub workflow: String,
    pub job: String,
}

impl WorkflowJob {
    pub fn display(&self) -> String {
        format!("{}:{}", self.workflow, self.job)
    }

    pub fn rel_path(&self) -> String {
        format!(".github/workflows/{}", self.workflow)
    }
}

pub fn compile(options: Options) -> Result<CompiledOptions> {
    validate::validate_options(&options)?;
    let trim = |s: String| s.trim().to_string();
    let allowed_labels = options
        .allowed_labels
        .map(|ls| ls.into_iter().map(trim).collect());
    let required_jobs = options
        .required_jobs
        .into_iter()
        .map(|(k, l)| {
            (
                parse_required_job_key(&k).expect("validated requiredJobs key"),
                trim(l),
            )
        })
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
            let jobs = es
                .into_iter()
                .map(|e| parse_workflow_job(&e).expect("validated"))
                .collect();
            (trim(l), jobs)
        })
        .collect();
    let restricted_labels: BTreeMap<String, RestrictedLabelPolicy> = options
        .restricted_labels
        .into_iter()
        .map(|(l, mut p)| {
            p.disallowed_action_prefixes =
                p.disallowed_action_prefixes.into_iter().map(trim).collect();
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

pub fn label_identity(label: &str) -> String {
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

pub fn parse_workflow_job(raw: &str) -> Option<WorkflowJob> {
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

#[cfg(test)]
mod tests;
