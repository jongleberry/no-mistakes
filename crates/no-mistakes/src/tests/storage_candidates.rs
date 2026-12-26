use super::{plan, Confidence, ImpactReason, SelectedTest};
use crate::codebase::dependencies::graph::DepGraph;
use crate::codebase::test_filter::TestFileFilter;
use std::collections::HashMap;
use std::path::{Path, PathBuf};

/// Generic planning and impact need recall even when no resource edge is proven.
pub(super) fn select(
    root: &Path,
    graph: &DepGraph,
    filter: &TestFileFilter,
    file: &Path,
    selected: &mut HashMap<PathBuf, SelectedTest>,
) {
    for test in super::setup_candidates::candidates(root, graph, file, None, Some(filter)) {
        plan::merge_selected_by_test_file(root, selected, &test);
    }
    select_storage(root, graph, filter, file, selected);
}

pub(super) fn select_storage(
    root: &Path,
    graph: &DepGraph,
    filter: &TestFileFilter,
    file: &Path,
    selected: &mut HashMap<PathBuf, SelectedTest>,
) {
    for (test, directory_fallback) in graph.possible_storage_tests(file) {
        if !directory_fallback && !filter.is_match(root, test) {
            continue;
        }
        let changed_file = plan::relative_path(root, file);
        let test_file = plan::relative_path(root, test);
        let reason = ImpactReason {
            path: vec![changed_file.clone(), test_file.clone()],
            changed_file,
            via: vec!["playwright-storage-state".into()],
            via_details: vec![None],
        };
        plan::merge_selected_by_test_file(
            root,
            selected,
            &SelectedTest {
                kind: None,
                native_scope: Default::default(),
                test_file,
                confidence: Confidence::Low,
                reasons: vec![reason],
                targets: vec![],
            },
        );
    }
}
