//! `github-actions-vitest-project-selection` configuration and workflow scan evaluation.

use serde::Deserialize;

mod command;
mod judge;
pub mod options;
mod runs;

pub const RULE_ID: &str = "github-actions-vitest-project-selection";

#[derive(Debug, Default, Deserialize)]
#[serde(default, rename_all = "camelCase", deny_unknown_fields)]
pub struct Options {
    pub projects: Vec<ProjectOption>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default, rename_all = "camelCase", deny_unknown_fields)]
pub struct ProjectOption {
    pub project: String,
    pub workflows: Vec<String>,
    pub name_filters: Option<String>,
}

pub use runs::check_parsed;
