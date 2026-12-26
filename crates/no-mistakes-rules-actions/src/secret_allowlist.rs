//! `github-actions-secret-allowlist` per-workflow and per-job secret allowlist evaluation.

mod composite;
mod emit;
mod findings;
mod job;
mod options;
mod scan;
mod visit;

pub use no_mistakes_actions_engine::ids::GITHUB_ACTIONS_SECRET_ALLOWLIST as RULE_ID;

pub use findings::unresolved;
pub use options::{compile_options, validate_options, CompiledOptions, Options, UnlistedWorkflows};
pub use scan::{check_source, LocalAction};

#[cfg(test)]
mod tests;
