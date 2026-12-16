use crate::codebase::analysis_session::AnalysisSession;
use crate::config::v2::NoMistakesConfig;
use anyhow::Result;
use no_mistakes_rule_kernel::finding::RuleFinding;
use std::path::Path;

mod execution;
mod inventory;
mod locations;
mod malformed;
#[cfg(test)]
mod prepare;
#[cfg(all(test, any(nm_shard_all, nm_shard_2)))]
mod secret_inventory_tests;
#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
mod tests;

pub use execution::diagnostics_prepared;
pub use no_mistakes_rules_actions::workflow_topology_policy::{validate_options, Options, RULE_ID};

pub(crate) fn check_prepared(
    root: &Path,
    config: &NoMistakesConfig,
    session: Option<&AnalysisSession>,
    sources: &crate::codebase::ts_source::SourceStore,
    inputs: &crate::codebase::ci_workflows::PreparedWorkflowTopologyInputs,
    config_path: Option<&Path>,
) -> Result<Vec<RuleFinding>> {
    diagnostics_prepared(root, config, session, sources, inputs, config_path, true)
        .map(|diagnostics| diagnostics.findings)
}
