use anyhow::Result;
use no_mistakes_core::codebase::rules::rule_set::WorkflowTopologyRequest;
mod execution;
mod inventory;
pub(crate) mod locations;
mod malformed;
pub use execution::diagnostics_prepared;
use no_mistakes_rules_actions::workflow_topology_policy::{Options, RULE_ID};

pub(super) fn diagnostics(
    request: WorkflowTopologyRequest<'_>,
) -> Result<no_mistakes_rule_kernel::file_diagnostics::AnalysisDiagnostics> {
    diagnostics_prepared(
        request.root,
        request.config,
        request.session,
        request.sources,
        request.inputs,
        request.config_path,
        request.defer_suppression,
    )
}
