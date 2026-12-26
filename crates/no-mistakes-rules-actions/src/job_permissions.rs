//! `github-actions-job-permissions` workflow permission inheritance and ceiling evaluation.

pub mod ceiling;
mod findings;
mod job;
mod permissions;
mod scan;

pub const RULE_ID: &str = no_mistakes_actions_engine::ids::GITHUB_ACTIONS_JOB_PERMISSIONS;

pub use ceiling::{validate_options, Options, PermissionLevel};
pub use findings::unresolved;
pub use scan::check_source;

#[cfg(test)]
mod tests;
