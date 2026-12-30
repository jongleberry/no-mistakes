use anyhow::Result;
#[cfg(test)]
use no_mistakes_core::codebase::dependencies::graph::GraphBuildPlan;
use no_mistakes_core::config::v2::NoMistakesConfig;
use no_mistakes_rule_kernel::finding::RuleFinding;
use std::path::Path;

mod application;
mod config_check;
mod first_import;
mod helpers;
mod prepared;
mod shared;
mod supplemental;
mod undecided;
pub use config_check::check_with_config;
pub use no_mistakes_core::codebase::rules::forbidden_dependencies::{
    eligible_partial_graph_plan, graph_plan, try_graph_plan, PreparedConfig, RULE_ID,
};
pub use prepared::diagnostics_with_prepared_facts_and_graph;
pub use shared::check_with_prepared_facts_and_graph;
#[cfg(test)]
use shared::union_allowed_set;

pub(crate) mod options;
mod selectors;
pub mod validate;
use options::Options;

/// Resolves the `DepGraph`'s `GraphConfigOptions` via default `--config`
/// discovery. Callers that already have an explicit `config_path` in scope
/// must use [`check_with_config`] instead, or a custom config changing
/// route/http/queue/dotnet/swift/terraform graph settings is silently
/// ignored for this rule's graph build.
pub fn check(
    root: &Path,
    config: &NoMistakesConfig,
    tsconfig_path: Option<&Path>,
) -> Result<Vec<RuleFinding>> {
    check_with_config(root, config, None, tsconfig_path)
}

#[cfg(test)]
mod tests;
