use super::super::json_assets::JsonAssetSelection;
use super::super::prepared_plan::PreparedTestPlanRequest;
use anyhow::Result;
use no_mistakes::codebase::dependencies::graph::DepGraph;

pub(super) fn prepared_graph<'a>(
    prepared: &'a PreparedTestPlanRequest,
    timing: Option<&mut crate::impacted_checks::timing::TimingTracker>,
) -> Result<(&'a DepGraph, &'a JsonAssetSelection)> {
    if prepared.graph_is_initialized() {
        prepared.graph_with_json_assets()
    } else if let Some(timing) = timing {
        timing.run_phase("graph", || prepared.graph_with_json_assets())
    } else {
        prepared.graph_with_json_assets()
    }
}
