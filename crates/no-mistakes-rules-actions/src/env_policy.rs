//! `github-actions-env-policy` evaluation on caller-provided workflow YAML.

use anyhow::{bail, Context, Result};
use no_mistakes_rule_kernel::finding::RuleFinding;
use no_mistakes_rule_kernel::validate_options::{compile_globs, nonblank, option};
use serde::Deserialize;
use serde_yaml::Value;
use std::collections::{BTreeMap, BTreeSet};

pub mod lines;
mod scan;
mod scopes;
pub(crate) mod unused;
pub use scopes::{shape_detail, visit_workflow_scopes, ScopeEvent};

pub use no_mistakes_actions_engine::ids::GITHUB_ACTIONS_ENV_POLICY as RULE_ID;

#[derive(Deserialize, Default, Clone)]
#[serde(default, deny_unknown_fields)]
pub struct Options {
    pub include: Vec<String>,
    pub required: BTreeMap<String, Value>,
    pub forbidden: Vec<String>,
    pub unused: Option<UnusedOption>,
}

#[derive(Clone)]
pub enum UnusedOption {
    Enabled(bool),
    Config(UnusedConfig),
}

no_mistakes_rule_kernel::option_shapes!(UnusedOption, "true, false or a mapping with `allow`", boolean => Enabled, mapping => Config);

#[derive(Clone, Deserialize, Default)]
#[serde(default, deny_unknown_fields)]
pub struct UnusedConfig {
    #[serde(deserialize_with = "no_mistakes_rule_kernel::config::option_shapes::present_list")]
    pub allow: Vec<String>,
}

pub struct Policy {
    pub required: BTreeMap<String, String>,
    pub forbidden: Vec<String>,
    pub unused: Option<UnusedPolicy>,
}

pub struct UnusedPolicy {
    pub allow: BTreeSet<String>,
}

pub fn scalar_text(value: &Value) -> Option<String> {
    match value {
        Value::String(text) => Some(text.clone()),
        Value::Number(number) => Some(number.to_string()),
        Value::Bool(flag) => Some(flag.to_string()),
        Value::Null => Some(String::new()),
        _ => None,
    }
}

pub fn compile(opts: &Options) -> Result<Policy> {
    compile_globs(opts.include.iter().map(String::as_str)).context("options.include")?;
    for (index, name) in opts.forbidden.iter().enumerate() {
        nonblank(RULE_ID, option("forbidden").index(index), name)?;
    }
    let mut required = BTreeMap::new();
    for (name, value) in &opts.required {
        nonblank(RULE_ID, option("required").key(name), name)?;
        let Some(text) = scalar_text(value) else {
            bail!("{RULE_ID}: required.{name} must be a string, number, or boolean");
        };
        if opts.forbidden.contains(name) {
            bail!("{RULE_ID}: {name} cannot be both required and forbidden");
        }
        required.insert(name.clone(), text);
    }
    let unused = compile_unused(opts.unused.as_ref())?;
    Ok(Policy {
        required,
        forbidden: opts.forbidden.clone(),
        unused,
    })
}

fn compile_unused(raw: Option<&UnusedOption>) -> Result<Option<UnusedPolicy>> {
    let Some(raw) = raw else {
        return Ok(None);
    };
    let enabled = match raw {
        UnusedOption::Enabled(enabled) => *enabled,
        UnusedOption::Config(_) => true,
    };
    if !enabled {
        return Ok(None);
    }
    let mut allow = BTreeSet::new();
    if let UnusedOption::Config(config) = raw {
        for (index, name) in config.allow.iter().enumerate() {
            nonblank(RULE_ID, option("unused").key("allow").index(index), name)?;
            allow.insert(name.clone());
        }
    }
    Ok(Some(UnusedPolicy { allow }))
}

pub fn check_parsed(
    rel: &str,
    source: &str,
    value: &Value,
    policy: &Policy,
) -> (Vec<RuleFinding>, Vec<RuleFinding>) {
    scan::check_parsed(rel, source, value, policy)
}

pub(crate) fn check_parsed_with_files(
    rel: &str,
    source: &str,
    value: &Value,
    policy: &Policy,
    tracked: Option<&dyn unused::TrackedFiles>,
) -> (Vec<RuleFinding>, Vec<RuleFinding>) {
    scan::check_parsed_with_files(rel, source, value, policy, tracked)
}

#[cfg(test)]
mod core_tests;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod unused_actions_tests;
#[cfg(test)]
mod unused_core_tests;
#[cfg(test)]
mod unused_import_tests;
#[cfg(test)]
mod unused_mention_tests;
#[cfg(test)]
mod unused_opaque_tests;
#[cfg(test)]
mod unused_powershell_tests;
#[cfg(test)]
mod unused_python_tests;
#[cfg(test)]
mod unused_review_tests;
#[cfg(test)]
mod unused_shell_tests;
