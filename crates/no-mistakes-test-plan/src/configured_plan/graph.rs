use crate::json_assets::JsonAssetSelection;
use crate::prepared_plan::PreparedTestPlanRequest;
use anyhow::Result;
use no_mistakes_core::codebase::dependencies::graph::DepGraph;

pub(super) fn prepared_graph<'a>(
    prepared: &'a PreparedTestPlanRequest,
    timing: Option<&mut crate::timing::TimingTracker>,
) -> Result<(&'a DepGraph, &'a JsonAssetSelection)> {
    if prepared.graph_is_initialized() {
        prepared.graph_with_json_assets()
    } else if let Some(timing) = timing {
        timing.run_phase("graph", || prepared.graph_with_json_assets())
    } else {
        prepared.graph_with_json_assets()
    }
}

// Manifest analysis handles dependency versions, but a test can also read the
// manifest itself. Restore only explicit JSON edges for group selection.
pub(super) fn selection_changes<'a>(
    prepared: &PreparedTestPlanRequest,
    graph: &DepGraph,
    framework: super::TestFramework,
    changed: &'a [std::path::PathBuf],
) -> std::borrow::Cow<'a, [std::path::PathBuf]> {
    use no_mistakes_core::codebase::dependencies::graph::{EdgeKind, NodeId};
    let mut files = prepared.selection_roots(graph, changed);
    if crate::prepared_plan::javascript_dependency_framework(Some(framework)) {
        let files = files.to_mut();
        for path in &prepared.collected.deleted {
            if prepared.prepared_graph_config().has_queue_diff_facts(path) && !files.contains(path)
            {
                files.push(path.clone());
            }
        }
    }
    if crate::prepared_plan::javascript_dependency_framework(Some(framework)) {
        for path in &prepared.changed_files {
            if prepared.package_manifest_analysis.handles(path)
                && graph
                    .dependents_of_node(&NodeId::file(path))
                    .into_iter()
                    .flatten()
                    .any(|(_, kind)| {
                        matches!(
                            kind,
                            EdgeKind::AssetImport
                                | EdgeKind::TypeImport
                                | EdgeKind::RequireResolve
                                | EdgeKind::ConditionalRequire
                                | EdgeKind::ConditionalDynamicImport
                        )
                    })
            {
                files.to_mut().push(path.clone());
            }
        }
    }
    files
}
