//! `github-actions-action-timeout-pair` evaluation on caller-provided
//! workflow YAML. Callers own file selection, source reads, suppression,
//! and diagnostic routing.

use serde::Deserialize;
use std::path::PathBuf;

pub mod line;
mod scan;
mod workflow_step;
pub mod yaml;

pub use scan::check_parsed;
pub use yaml::wrapper_rel;

pub use no_mistakes_actions_engine::ids::GITHUB_ACTIONS_ACTION_TIMEOUT_PAIR as RULE_ID;

pub const DEFAULT_INCLUDE: &[&str] = &[
    ".github/workflows/**/*.yml",
    ".github/workflows/**/*.yaml",
    ".github/actions/**/action.yml",
    ".github/actions/**/action.yaml",
];

fn default_true() -> bool {
    true
}

#[derive(Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Options {
    pub include: Vec<String>,
    pub uses: Vec<String>,
    pub step_timeout_minutes: Option<u64>,
    pub nested_input: String,
    pub nested_timeout_seconds: Option<u64>,
    pub nested_below_step_timeout: bool,
    #[serde(default = "default_true")]
    pub forbid_nested_in_composite: bool,
}

impl Default for Options {
    fn default() -> Self {
        Self {
            include: Vec::new(),
            uses: Vec::new(),
            step_timeout_minutes: None,
            nested_input: String::new(),
            nested_timeout_seconds: None,
            nested_below_step_timeout: false,
            forbid_nested_in_composite: true,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum UsesSpec {
    Exact(String),
    Prefix(String),
}

pub struct CompiledOptions {
    pub include: Vec<String>,
    pub uses: Vec<UsesSpec>,
    pub step_timeout_minutes: Option<u64>,
    pub nested_input: String,
    pub nested_timeout_seconds: Option<u64>,
    pub nested_below_step_timeout: bool,
    pub unanalyzable: no_mistakes_rule_kernel::file_diagnostics::Unanalyzable,
    pub forbid_nested_in_composite: bool,
    pub target_roots: Vec<PathBuf>,
}

pub fn compile_options(opts: Options) -> CompiledOptions {
    let include = if opts.include.is_empty() {
        DEFAULT_INCLUDE.iter().map(|p| (*p).to_string()).collect()
    } else {
        opts.include
    };
    CompiledOptions {
        include,
        uses: opts
            .uses
            .into_iter()
            .filter_map(|entry| {
                let normalized = yaml::normalize_uses(&entry);
                if normalized.is_empty() {
                    None
                } else if normalized.ends_with('@') {
                    Some(UsesSpec::Prefix(normalized.to_ascii_lowercase()))
                } else {
                    Some(UsesSpec::Exact(normalized))
                }
            })
            .collect(),
        step_timeout_minutes: opts.step_timeout_minutes,
        nested_input: opts.nested_input,
        nested_timeout_seconds: opts.nested_timeout_seconds,
        nested_below_step_timeout: opts.nested_below_step_timeout,
        unanalyzable: no_mistakes_rule_kernel::file_diagnostics::Unanalyzable::default(),
        forbid_nested_in_composite: opts.forbid_nested_in_composite,
        target_roots: Vec::new(),
    }
}

#[cfg(test)]
mod tests;
