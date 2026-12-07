use super::permissions::ALL_SCOPES;
use super::{permissions, RULE_ID};
use anyhow::Result;
use no_mistakes_rule_kernel::validate_options::{invalid, nonblank, option};
use serde::Deserialize;
use std::collections::BTreeMap;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum PermissionLevel {
    None,
    Read,
    Write,
}

impl PermissionLevel {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::None => "none",
            Self::Read => "read",
            Self::Write => "write",
        }
    }
}

#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase", deny_unknown_fields)]
pub struct Options {
    pub require_workflow_permissions: bool,
    pub default_ceiling: Option<BTreeMap<String, PermissionLevel>>,
    pub ceilings: BTreeMap<String, BTreeMap<String, PermissionLevel>>,
}

pub fn validate_options(options: &Options) -> Result<()> {
    if let Some(default) = &options.default_ceiling {
        validate_scopes("defaultCeiling", None, default)?;
    }
    for (target, scopes) in &options.ceilings {
        validate_target(target)?;
        validate_scopes("ceilings", Some(target), scopes)?;
    }
    Ok(())
}

fn validate_target(target: &str) -> Result<()> {
    let path = option("ceilings").key(target);
    nonblank(RULE_ID, path.clone(), target)?;
    if target.trim() != target {
        return Err(invalid(
            RULE_ID,
            path,
            "must not have leading or trailing whitespace",
        ));
    }
    let (workflow, job) = match target.split_once('#') {
        Some((workflow, job)) => (workflow, Some(job)),
        None => (target, None),
    };
    if crate::download_integrity::gha_kind(workflow) != Some(false) {
        return Err(invalid(
            RULE_ID,
            path,
            "must select a direct workflow path under `.github/workflows/*.yml` or `.yaml`",
        ));
    }
    if let Some(job) = job {
        if job.is_empty() || job.trim() != job || job.contains('#') {
            return Err(invalid(
                RULE_ID,
                path,
                "job ceiling key must be `workflow-path#job-id`",
            ));
        }
    }
    Ok(())
}

fn validate_scopes(
    field: &str,
    target: Option<&str>,
    scopes: &BTreeMap<String, PermissionLevel>,
) -> Result<()> {
    for scope in scopes.keys() {
        if !permissions::valid_scope(scope) {
            let mut path = option(field);
            if let Some(target) = target {
                path = path.key(target);
            }
            return Err(invalid(
                RULE_ID,
                path.key(scope),
                "unknown GitHub Actions permission scope",
            ));
        }
    }
    Ok(())
}

pub(super) fn effective_ceiling(
    options: &Options,
    rel: &str,
    job_id: &str,
) -> Option<BTreeMap<&'static str, PermissionLevel>> {
    let job_key = format!("{rel}#{job_id}");
    let wf_ceiling = options.ceilings.get(rel);
    let job_ceiling = options.ceilings.get(&job_key);
    if options.default_ceiling.is_none() && wf_ceiling.is_none() && job_ceiling.is_none() {
        return None;
    }
    let mut ceiling: BTreeMap<&'static str, PermissionLevel> = ALL_SCOPES
        .iter()
        .map(|scope| (*scope, PermissionLevel::None))
        .collect();
    for layer in [options.default_ceiling.as_ref(), wf_ceiling, job_ceiling]
        .into_iter()
        .flatten()
    {
        for (scope, level) in layer {
            if let Some(entry) = ceiling.get_mut(scope.as_str()) {
                *entry = *level;
            }
        }
    }
    Some(ceiling)
}

pub(super) fn exceeded_scopes(
    grants: &BTreeMap<String, PermissionLevel>,
    ceiling: &BTreeMap<&'static str, PermissionLevel>,
) -> Vec<String> {
    grants
        .iter()
        .filter_map(|(scope, granted)| {
            let allowed = ceiling.get(scope.as_str()).copied()?;
            (*granted > allowed).then(|| {
                format!(
                    "{scope}: {} (ceiling: {})",
                    granted.as_str(),
                    allowed.as_str()
                )
            })
        })
        .collect()
}
