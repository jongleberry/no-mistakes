//! Shared rule mechanics. The facade supplies request data and registers rules.

pub mod allow_shrink;
pub mod baseline;
pub mod call_graph;
pub mod check_ratchet;
pub mod config;
pub mod config_entries;
pub mod diagnostics;
pub mod disable_comments;
pub mod effect_policy;
pub mod file_diagnostics;
pub mod finding;
pub mod finite_set;
pub mod git_partial_clone;
pub mod lcov_providers;
pub mod md_links;
pub mod path_filter;
pub mod postgres_unanalyzable_schema;
pub mod rule_context;
pub mod rule_ids;
pub mod run;
pub mod source_access;
pub mod suppression;
pub mod syntax;
pub mod text;
pub mod validate_options;

pub mod allow_usage;
pub mod input_failure;
#[doc(hidden)]
pub mod paths;
#[doc(hidden)]
pub mod workspace_glob;
#[doc(hidden)]
pub use regex_syntax;

#[cfg(test)]
#[path = "../../no-mistakes-cli/tests/common/allow_shrink_repo.rs"]
mod allow_shrink_repo;
#[cfg(test)]
mod postgres_unanalyzable_schema_tests;
#[cfg(test)]
mod text_tests;
