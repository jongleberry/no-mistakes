//! `github-actions-env-policy` evaluation on caller-provided workflow YAML.

use anyhow::{bail, Context, Result};
use no_mistakes_rule_kernel::finding::RuleFinding;
use no_mistakes_rule_kernel::validate_options::ConfigPath;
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
    let mut builder = globset::GlobSetBuilder::new();
    for pattern in &opts.include {
        builder
            .add(globset::Glob::new(pattern.trim_start_matches("./")).context("options.include")?);
    }
    builder.build().context("options.include")?;
    for (index, name) in opts.forbidden.iter().enumerate() {
        nonblank(option("forbidden").index(index), name)?;
    }
    let mut required = BTreeMap::new();
    for (name, value) in &opts.required {
        nonblank(option("required").key(name), name)?;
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

fn nonblank(path: ConfigPath, value: &str) -> Result<()> {
    if value.trim().is_empty() {
        let mut field = String::new();
        for segment in path.as_slice() {
            match segment {
                no_mistakes_rule_kernel::validate_options::Segment::Key(name) => {
                    if !field.is_empty() {
                        field.push('.');
                    }
                    field.push_str(name);
                }
                no_mistakes_rule_kernel::validate_options::Segment::Index(index) => {
                    field.push_str(&format!("[{index}]"));
                }
            }
        }
        return Err(
            no_mistakes_rule_kernel::validate_options::OptionLocation::semantic(
                path,
                format!("invalid options for rule `{RULE_ID}` at {field}: must be nonblank"),
            ),
        );
    }
    Ok(())
}

fn option(key: &str) -> ConfigPath {
    ConfigPath::default().key("options").key(key)
}

pub fn check_parsed(
    rel: &str,
    source: &str,
    value: &Value,
    policy: &Policy,
) -> (Vec<RuleFinding>, Vec<RuleFinding>) {
    scan::check_parsed(rel, source, value, policy)
}

pub fn check_source(rel: &str, source: &str, policy: &Policy) -> Vec<RuleFinding> {
    match serde_yaml::from_str::<Value>(source) {
        Ok(value) => {
            let (mut findings, undecidable) = check_parsed(rel, source, &value, policy);
            findings.extend(undecidable);
            findings
        }
        Err(_) => Vec::new(),
    }
}

#[cfg(test)]
mod tests;
