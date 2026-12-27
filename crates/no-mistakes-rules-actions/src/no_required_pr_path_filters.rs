//! `github-actions-no-required-pr-path-filters` option validation and workflow YAML evaluation.

use crate::download_integrity::gha_kind;
use anyhow::{ensure, Result};
use no_mistakes_rule_kernel::validate_options::format_invalid_option;
use serde::Deserialize;
use std::collections::BTreeSet;

mod inspect;

pub use inspect::{check_parsed, unanalyzable};

pub use no_mistakes_actions_engine::ids::GITHUB_ACTIONS_NO_REQUIRED_PR_PATH_FILTERS as RULE_ID;

#[derive(Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Options {
    pub workflows: Vec<String>,
}

pub fn collect_option_errors(options: &Options, errors: &mut BTreeSet<String>) {
    if options.workflows.is_empty() {
        errors.insert(format_invalid_option(
            RULE_ID,
            "workflows",
            &options.workflows,
            "a non-empty list of literal workflow paths directly under .github/workflows",
        ));
        return;
    }
    for workflow in &options.workflows {
        if gha_kind(workflow) != Some(false) || workflow.contains(['\\', '*', '?', '[', ']']) {
            errors.insert(format_invalid_option(
                RULE_ID,
                "workflows",
                workflow,
                "a literal path directly under .github/workflows",
            ));
        }
    }
}

pub fn validate_configured_workflows(
    workflows: &BTreeSet<String>,
    present: &BTreeSet<String>,
    selected: &BTreeSet<String>,
) -> Result<()> {
    let mut parts = Vec::new();
    let missing: Vec<&str> = workflows
        .iter()
        .filter(|workflow| !present.contains(workflow.as_str()))
        .map(String::as_str)
        .collect();
    if !missing.is_empty() {
        parts.push(format!(
            "configured workflows matched no workflow file: {}",
            missing.join(", ")
        ));
    }
    let excluded: Vec<&str> = workflows
        .iter()
        .filter(|workflow| {
            present.contains(workflow.as_str()) && !selected.contains(workflow.as_str())
        })
        .map(String::as_str)
        .collect();
    if !excluded.is_empty() {
        parts.push(format!(
            "configured workflows were excluded by config: {}",
            excluded.join(", ")
        ));
    }
    ensure!(parts.is_empty(), "{RULE_ID}: {}", parts.join("; "));
    Ok(())
}

#[cfg(test)]
mod tests;
