use super::RULE_ID;
use crate::workflow_selector::parse_workflow_or_job_key;
use anyhow::Result;
use no_mistakes_rule_kernel::validate_options::{invalid, option, ConfigPath};
use serde::Deserialize;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase", deny_unknown_fields)]
pub struct Options {
    pub unlisted_workflows: UnlistedWorkflows,
    pub allowed: BTreeMap<String, Vec<String>>,
    pub built_in_exemptions: Option<Vec<String>>,
}

#[derive(Default, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum UnlistedWorkflows {
    #[default]
    Ignore,
    Deny,
}

#[derive(Clone, Copy)]
pub(super) enum Allow<'a> {
    Listed(&'a BTreeSet<String>),
    Unlisted(&'a str),
}

pub struct CompiledOptions {
    deny_unlisted: bool,
    pub(super) workflow_allowed: BTreeMap<String, BTreeSet<String>>,
    pub(super) job_allowed: BTreeMap<(String, String), BTreeSet<String>>,
    pub(super) governed_workflows: BTreeSet<String>,
    pub(super) exemptions: BTreeSet<String>,
}

impl CompiledOptions {
    pub fn is_empty(&self) -> bool {
        !self.deny_unlisted && self.workflow_allowed.is_empty() && self.job_allowed.is_empty()
    }

    pub fn governs_workflow(&self, rel: &str) -> bool {
        self.deny_unlisted || self.governed_workflows.contains(rel)
    }

    pub(super) fn for_workflow<'a>(&'a self, rel: &'a str) -> Option<Allow<'a>> {
        self.workflow_allowed
            .get(rel)
            .map(Allow::Listed)
            .or_else(|| self.deny_unlisted.then_some(Allow::Unlisted(rel)))
    }

    pub(super) fn for_job<'a>(&'a self, rel: &'a str, job_id: &str) -> Option<Allow<'a>> {
        self.job_allowed
            .get(&(rel.to_owned(), job_id.to_owned()))
            .map(Allow::Listed)
            .or_else(|| self.for_workflow(rel))
    }
}

pub fn validate_options(options: &Options) -> Result<()> {
    compile_options(options).map(|_| ())
}

pub fn compile_options(options: &Options) -> Result<CompiledOptions> {
    let mut workflow_allowed = BTreeMap::new();
    let mut job_allowed = BTreeMap::new();
    let mut governed_workflows = BTreeSet::new();
    for (target, secrets) in &options.allowed {
        let (workflow, job) = parse_workflow_or_job_key(RULE_ID, "allowed", target)?;
        governed_workflows.insert(workflow.clone());
        let compiled = validate_secret_list(secrets, option("allowed").key(target))?;
        match job {
            Some(job_id) => {
                job_allowed.insert((workflow, job_id), compiled);
            }
            None => {
                workflow_allowed.insert(workflow, compiled);
            }
        }
    }
    let defaults = vec!["GITHUB_TOKEN".to_owned()];
    let exemptions = validate_secret_list(
        options.built_in_exemptions.as_ref().unwrap_or(&defaults),
        option("builtInExemptions"),
    )?;
    Ok(CompiledOptions {
        deny_unlisted: matches!(options.unlisted_workflows, UnlistedWorkflows::Deny),
        workflow_allowed,
        job_allowed,
        governed_workflows,
        exemptions,
    })
}

fn validate_secret_list(secrets: &[String], path: ConfigPath) -> Result<BTreeSet<String>> {
    let mut set = BTreeSet::new();
    for (index, name) in secrets.iter().enumerate() {
        let entry_path = path.clone().index(index);
        if !is_valid_secret_name(name) {
            return Err(invalid(
                RULE_ID,
                entry_path,
                "secret name must match `[A-Za-z_][A-Za-z0-9_]*`",
            ));
        }
        let lower = name.to_ascii_lowercase();
        if !set.insert(lower) {
            return Err(invalid(
                RULE_ID,
                entry_path,
                format!("duplicate secret name `{name}`"),
            ));
        }
    }
    Ok(set)
}

fn is_valid_secret_name(name: &str) -> bool {
    let mut bytes = name.bytes();
    bytes
        .next()
        .is_some_and(|byte| byte.is_ascii_alphabetic() || byte == b'_')
        && bytes.all(|byte| byte.is_ascii_alphanumeric() || byte == b'_')
}
