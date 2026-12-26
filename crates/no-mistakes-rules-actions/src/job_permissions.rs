//! `github-actions-job-permissions` workflow permission inheritance and ceiling evaluation.

pub mod ceiling;
mod findings;
mod job;
mod permissions;
mod scan;

pub use no_mistakes_actions_engine::ids::GITHUB_ACTIONS_JOB_PERMISSIONS as RULE_ID;

pub use ceiling::{validate_options, Options, PermissionLevel};
pub use findings::unresolved;
pub use scan::check_source;

#[cfg(test)]
mod tests;
