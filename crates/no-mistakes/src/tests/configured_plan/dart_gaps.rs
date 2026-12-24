//! Dart tests that nothing proves to be unrelated to the change.
use super::finalize::append_native_fallback_picks;
use super::relative_path;
use crate::tests::configured_plan_candidates::{merge_selected, selected_from_paths};
use crate::tests::{SelectedTest, TestFramework, TestPlanGroupResult, Warning};
use no_mistakes::codebase::dependencies::graph::{DartGapReach, DepGraph};
use std::collections::{BTreeMap, BTreeSet, HashSet};
use std::path::{Path, PathBuf};

type Report<'a> = (
    &'a mut Vec<TestPlanGroupResult>,
    &'a mut Vec<String>,
    &'a mut Vec<Warning>,
);

/// Select the tests that can depend on the change through a directive that leads
/// nowhere, and name that directive.
pub(super) fn select(
    (framework, root, graph, all_tests): (TestFramework, &Path, &DepGraph, &[PathBuf]),
    (changed_files, deleted_files): (&[PathBuf], &[PathBuf]),
    global_limit: Option<usize>,
    used: &mut HashSet<String>,
    selected_map: &mut BTreeMap<PathBuf, SelectedTest>,
    (group_results, fallback_reasons, warnings): Report<'_>,
) {
    if framework != TestFramework::Dart {
        return;
    }
    let changed = changed_files.iter().chain(deleted_files);
    let changed: Vec<&Path> = changed.map(PathBuf::as_path).collect();
    let open: Vec<PathBuf> = all_tests
        .iter()
        .filter(|test| !selected_map.contains_key(*test))
        .cloned()
        .collect();
    let mut candidates = BTreeMap::<String, SelectedTest>::new();
    let mut files = BTreeSet::new();
    for gap in graph.dart_gaps_reaching(&changed, &open) {
        let file = relative_path(root, &gap.file);
        let via = "unread Dart dependency";
        for mut test in selected_from_paths(root, &gap.dependents, via, Some(&gap.changed)) {
            if test.test_file != file {
                test.reasons[0].path.insert(1, file.clone());
                test.reasons[0].via.push("dart".to_string());
            }
            candidates
                .entry(test.test_file.clone())
                .and_modify(|existing| merge_selected(existing, &test))
                .or_insert(test);
        }
        warnings.push(warning(&gap, file.clone(), "The plan selects them"));
        files.insert(format!("`{file}`"));
    }
    if !files.is_empty() {
        let files: Vec<_> = files.into_iter().collect();
        fallback_reasons.push(format!(
            "the dependencies of {} could not be determined; selecting the Dart tests that depend on them",
            files.join(", ")
        ));
    }
    let limit = global_limit.map(|limit| limit.saturating_sub(used.len()));
    append_native_fallback_picks(
        root,
        all_tests,
        limit,
        candidates.into_values().collect(),
        used,
        selected_map,
        group_results,
    );
}

/// Name the directive, and what the caller does with the tests behind it.
pub(in crate::tests) fn warning(gap: &DartGapReach, file: String, outcome: &str) -> Warning {
    Warning {
        r#type: "unanalyzable-dart-source".to_string(),
        message: format!(
            "{}, so nothing proves that the {} Dart test(s) behind this file are unrelated to the change. {outcome}.",
            gap.detail,
            gap.dependents.len()
        ),
        file,
        line: Some(gap.line),
    }
}
