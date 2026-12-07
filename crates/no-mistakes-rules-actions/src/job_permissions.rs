//! `github-actions-job-permissions` workflow permission inheritance evaluation.

use serde::Deserialize;

mod findings;
mod permissions;
mod scan;

pub const RULE_ID: &str = "github-actions-job-permissions";

#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase", deny_unknown_fields)]
pub struct Options {
    pub require_workflow_permissions: bool,
}

pub use findings::unresolved;
pub use scan::check_source;

#[cfg(test)]
mod tests;
