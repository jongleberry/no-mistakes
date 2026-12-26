//! `github-actions-vitest-project-selection` configuration and workflow scan evaluation.

use serde::Deserialize;

mod command;
mod judge;
pub mod options;
mod runs;

pub use no_mistakes_actions_engine::ids::GITHUB_ACTIONS_VITEST_PROJECT_SELECTION as RULE_ID;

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
