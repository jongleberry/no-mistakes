use no_mistakes_core::codebase::dependencies::graph::DepGraph;
use no_mistakes_core::codebase::test_filter::TestFileFilter;
use no_mistakes_core::tests::{plan, Confidence, ImpactReason, SelectedTest};
use std::collections::HashMap;
use std::path::{Path, PathBuf};

/// Generic planning and impact need recall even when no resource edge is proven.
pub fn select(
    root: &Path,
    graph: &DepGraph,
    filter: &TestFileFilter,
    file: &Path,
    selected: &mut HashMap<PathBuf, SelectedTest>,
) {
    for test in super::setup_candidates::candidates(root, graph, file, None, Some(filter)) {
        crate::plan::merge_selected_by_test_file(root, selected, &test);
    }
    select_storage(root, graph, filter, file, selected);
}

pub fn select_storage(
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
        let reason = ImpactReason::new(
            changed_file.clone(),
            vec![changed_file, test_file.clone()],
            vec!["playwright-storage-state".into()],
            vec![None],
        );
        crate::plan::merge_selected_by_test_file(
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
