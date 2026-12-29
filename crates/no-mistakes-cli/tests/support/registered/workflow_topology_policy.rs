use crate::codebase::analysis_session::AnalysisSession;
use crate::codebase::ci_workflows::PreparedWorkflowTopologyInputs;
use crate::codebase::rules::workflow_topology_policy::*;
use crate::codebase::ts_source::SourceStore;
use crate::config::v2::NoMistakesConfig;
use anyhow::Result;
use no_mistakes_register_ops::actions::workflow_topology_policy::locations;
use no_mistakes_rule_kernel::finding::RuleFinding;
use no_mistakes_rules_actions::workflow_topology_policy::Options;
use std::path::Path;
mod prepare;
mod secret_inventory_tests;
mod tests;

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
