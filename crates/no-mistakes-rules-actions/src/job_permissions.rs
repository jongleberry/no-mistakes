//! `github-actions-job-permissions` workflow permission inheritance and ceiling evaluation.

pub mod ceiling;
mod findings;
mod job;
mod permissions;
mod scan;

pub const RULE_ID: &str = "github-actions-job-permissions";

pub use ceiling::{validate_options, Options, PermissionLevel};
pub use findings::unresolved;
pub use scan::check_source;

#[cfg(test)]
mod tests;
