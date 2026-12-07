//! `github-actions-env-policy` evaluation on caller-provided workflow YAML.

use anyhow::{bail, Context, Result};
use no_mistakes_rule_kernel::finding::RuleFinding;
use no_mistakes_rule_kernel::validate_options::{compile_globs, nonblank, option};
use serde::Deserialize;
use serde_yaml::Value;
use std::collections::BTreeMap;

pub mod lines;
mod scan;
mod scopes;
pub use scopes::{shape_detail, visit_workflow_scopes, ScopeEvent};

pub const RULE_ID: &str = "github-actions-env-policy";

#[derive(Deserialize, Default, Clone)]
#[serde(default, deny_unknown_fields)]
pub struct Options {
    pub include: Vec<String>,
    pub required: BTreeMap<String, Value>,
    pub forbidden: Vec<String>,
}

pub struct Policy {
    pub required: BTreeMap<String, String>,
    pub forbidden: Vec<String>,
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
    Ok(Policy {
        required,
        forbidden: opts.forbidden.clone(),
    })
}

pub fn check_parsed(
    rel: &str,
    source: &str,
    value: &Value,
    policy: &Policy,
) -> (Vec<RuleFinding>, Vec<RuleFinding>) {
    scan::check_parsed(rel, source, value, policy)
}

#[cfg(test)]
mod tests;
