use super::{import_deletions, trace_deleted_importer_generic};
use crate::prepared_plan::PreparedTestPlanRequest;
use no_mistakes_core::codebase::dependencies::graph::{DepGraph, NodeId};
use no_mistakes_core::codebase::test_filter::TestFileFilter;
use no_mistakes_core::tests::plan::relative_path;
use no_mistakes_core::tests::{warning_key, SelectedTest, Warning, WarningKey};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

pub fn trace_deleted_files(
    prepared: &PreparedTestPlanRequest,
    graph: &DepGraph,
    test_filter: &TestFileFilter,
    root: &Path,
    selected_map: &mut HashMap<PathBuf, SelectedTest>,
    warnings: &mut Vec<Warning>,
    warnings_seen: &mut HashSet<WarningKey>,
) {
    let deletions = import_deletions(prepared);
    for deleted in &deletions {
        for warning in super::angular::angular_warnings(graph, root, deleted) {
            if warnings_seen.insert(warning_key(&warning)) {
                warnings.push(warning);
            }
        }
        crate::storage_candidates::select(root, graph, test_filter, deleted, selected_map);
        let start_node = NodeId::file(deleted.clone());
        let rel_deleted = relative_path(root, deleted);
        if let Some(neighbors) = graph.dependents_of_node(&start_node) {
            for (neighbor, _kind) in neighbors {
                let NodeId::File(neighbor_path) = neighbor else {
                    continue;
                };
                trace_deleted_importer_generic(
                    neighbor_path,
                    &rel_deleted,
                    graph,
                    test_filter,
                    root,
                    selected_map,
                );
            }
        }
    }
    if !deletions.is_empty() {
        for test in selected_map.values_mut() {
            test.dedup_reasons_from(0);
        }
    }
    // A manual input has no diff status, even when its tracked file is missing.
    for deleted in &prepared.collected.deleted {
        let rel_deleted = relative_path(root, deleted);
        let warn = Warning {
            r#type: "deleted-file".to_string(),
            message: format!("File `{}` was deleted.", rel_deleted),
            file: rel_deleted,
            line: None,
        };
        if warnings_seen.insert(warning_key(&warn)) {
            warnings.push(warn);
        }
    }
}

pub(crate) fn next_project_root(path: &Path) -> bool {
    path.join("app").is_dir()
        || path.join("pages").is_dir()
        || path.join("src").join("app").is_dir()
        || path.join("src").join("pages").is_dir()
}

#[cfg(test)]
#[path = "deleted_trace_tests.rs"]
mod tests;
