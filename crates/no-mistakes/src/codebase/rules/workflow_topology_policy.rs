use super::rule_set::WorkflowTopologyRequest;
use crate::codebase::analysis_session::AnalysisSession;
use crate::codebase::ci_workflows::PreparedWorkflowTopologyInputs;
use crate::codebase::ts_source::SourceStore;
use crate::config::v2::NoMistakesConfig;
use anyhow::Result;
use no_mistakes_rule_kernel::file_diagnostics::AnalysisDiagnostics;
use no_mistakes_rule_kernel::finding::RuleFinding;
use std::path::Path;

pub use no_mistakes_actions_engine::ids::WORKFLOW_TOPOLOGY_POLICY as RULE_ID;

#[doc(hidden)]
pub fn diagnostics_prepared(
    root: &Path,
    config: &NoMistakesConfig,
    session: Option<&AnalysisSession>,
    sources: &SourceStore,
    inputs: &PreparedWorkflowTopologyInputs,
    config_path: Option<&Path>,
    defer_suppression: bool,
) -> Result<AnalysisDiagnostics> {
    (super::rule_set::actions().workflow_topology_policy.diagnostics)(WorkflowTopologyRequest {
        root,
        config,
        session,
        sources,
        inputs,
        config_path,
        defer_suppression,
    })
}

pub(crate) fn check_prepared(
    root: &Path,
    config: &NoMistakesConfig,
    session: Option<&AnalysisSession>,
    sources: &SourceStore,
    inputs: &PreparedWorkflowTopologyInputs,
    config_path: Option<&Path>,
) -> Result<Vec<RuleFinding>> {
    diagnostics_prepared(root, config, session, sources, inputs, config_path, true)
        .map(|diagnostics| diagnostics.findings)
}

#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
use super::rule_set::registration::actions::workflow_topology_policy::locations;
#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
use no_mistakes_rules_actions::workflow_topology_policy::Options;
#[cfg(test)]
mod prepare;
#[cfg(all(test, any(nm_shard_all, nm_shard_2)))]
mod secret_inventory_tests;
#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
mod tests;

