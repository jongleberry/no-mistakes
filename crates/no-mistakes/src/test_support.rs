#[cfg(test)]
pub(crate) mod allocations;
mod check_json;
mod git;
mod git_extended;
mod gitignore_fixture;
mod js_string;
mod missing_paths;
mod workflow_topology_impact;

pub use check_json::{check_json, CheckJsonArg};
pub use git::{git_add_all, git_init};
pub use git_extended::{git_add_force, git_commit_all, git_config, git_skip_worktree};
pub use gitignore_fixture::{
    materialize_gitignore_fixture, materialize_saved_fixture, materialize_saved_fixture_into,
};
pub use js_string::{
    js_string_literal, materialize_quote_containing_fixture, replace_quoted_placeholder,
};
pub use missing_paths::{materialize_missing_paths_fixture, traversal_root_fixture};
pub use workflow_topology_impact::materialize_workflow_topology_impact_fixture;

pub fn fixture_root(name: &str) -> std::path::PathBuf {
    std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("fixtures")
        .join(name)
}

pub fn rule_fixture_root(rule: &str) -> std::path::PathBuf {
    std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules")
        .join(rule)
        .join("fixture")
}

pub fn tempdir() -> std::io::Result<tempfile::TempDir> {
    tempfile::tempdir()
}

mod policy_advisories;
pub use policy_advisories::{without_hygiene_advisories, without_hygiene_advisory_json};

#[cfg(feature = "test-support")]
mod queue_graph;
#[cfg(feature = "test-support")]
pub mod registered;
#[cfg(feature = "test-support")]
pub use queue_graph::queue_graph;
#[cfg(feature = "test-support")]
pub mod entrypoints;

/// Expand check rows for per-rule contracts, including secondary IDs.
pub fn check_rule_ids(row: &serde_json::Value) -> impl Iterator<Item = &str> {
    row["affectedRules"]
        .as_array()
        .map_or_else(|| std::slice::from_ref(&row["rule"]), Vec::as_slice)
        .iter()
        .map(|id| id.as_str().unwrap())
}
