use super::TestFramework;
use crate::prepared_plan::PreparedTestPlanRequest;
use no_mistakes_core::codebase::dependencies::graph::{DepGraph, EdgeKind, NodeId};
use no_mistakes_core::integration_tests::project_config::resolve_config_path;
use std::borrow::Cow;
use std::path::{Path, PathBuf};

// Scope only dependency traversal. The change inventory, explicit triggers,
// and the canonical graph still describe the entire file.
pub(super) fn roots<'a>(
    prepared: &PreparedTestPlanRequest,
    graph: &DepGraph,
    framework: TestFramework,
    changed: &'a [PathBuf],
) -> Cow<'a, [PathBuf]> {
    let policies = &prepared.config.tests.playwright.projects;
    if framework != TestFramework::Playwright
        || policies.is_empty()
        || prepared.collected.diff_files.is_empty()
    {
        return Cow::Borrowed(changed);
    }
    let covered = policies.keys().map(String::as_str).collect();
    let mut roots = Cow::Borrowed(changed);
    let configs: std::collections::BTreeSet<_> = prepared
        .playwright_projects()
        .into_iter()
        .flatten()
        .filter_map(|project| project.config.as_deref())
        .collect();
    for config in configs {
        let path = resolve_config_path(&prepared.root, config);
        if !roots.contains(&path) || !only_setup_edges(graph, &path) {
            continue;
        }
        let Ok((before, after)) = crate::json_assets::diff::endpoints(
            prepared.args(),
            &prepared.collected,
            prepared.source_store(),
            &prepared.revisions,
            &path,
        ) else {
            continue;
        };
        if no_mistakes_playwright::playwright_config::outside_projects(
            &path, &before, &after, &covered,
        ) {
            roots.to_mut().retain(|file| file != &path);
        }
    }
    roots
}

// A real import or explicit file read must still reach its consumers.
fn only_setup_edges(graph: &DepGraph, path: &Path) -> bool {
    graph.dependents_of_node(&NodeId::file(path)).into_iter().flatten().all(|(node, kind)| {
        *kind == EdgeKind::Resource && matches!(node, NodeId::File(file) if graph.resource_edge_details(file, path).is_none())
    })
}
