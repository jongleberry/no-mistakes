use no_mistakes_core::codebase::dependencies::graph::{DepGraph, NodeId};
use no_mistakes_core::codebase::test_filter::TestFileFilter;
use no_mistakes_core::tests::{
    group_dynamic_resource_warnings, push_resource_diagnostics_for_framework, warning_key,
    SelectedTest, TestFramework, Warning, WarningFiles, WarningKey,
};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::{Path, PathBuf};

fn is_sample_only(test: &SelectedTest) -> bool {
    !test.reasons.is_empty()
        && test
            .reasons
            .iter()
            .all(|reason| !reason.via.is_empty() && reason.via.iter().all(|v| v == "sample"))
}

pub(crate) fn finish_configured(
    framework: TestFramework,
    warning_files: WarningFiles,
    (root, graph, changed_files, discovered_tests): (&Path, &DepGraph, &[PathBuf], &[PathBuf]),
    selected_map: &BTreeMap<PathBuf, SelectedTest>,
    warnings: &mut Vec<Warning>,
) {
    if !graph.resource_diagnostics().is_empty() {
        let mut seen: HashSet<WarningKey> = warnings.iter().map(warning_key).collect();
        for changed in changed_files {
            push_resource_diagnostics_for_framework(
                graph,
                root,
                changed,
                Some(framework),
                warnings,
                &mut seen,
            );
        }
        for (test_path, test) in selected_map {
            if is_sample_only(test) {
                continue;
            }
            push_resource_diagnostics_for_framework(
                graph,
                root,
                test_path,
                Some(framework),
                warnings,
                &mut seen,
            );
        }
        let all_test_set: HashSet<&Path> = discovered_tests.iter().map(PathBuf::as_path).collect();
        let starts: Vec<NodeId> = changed_files.iter().map(NodeId::file).collect();
        for consumer in graph.reached_diagnostic_consumers(&starts, |p| all_test_set.contains(p)) {
            push_resource_diagnostics_for_framework(
                graph,
                root,
                &consumer,
                Some(framework),
                warnings,
                &mut seen,
            );
        }
    }
    group_dynamic_resource_warnings(warnings, Some(framework), warning_files);
    warnings.sort_by(|a, b| {
        (&a.file, a.line, &a.r#type, &a.message).cmp(&(&b.file, b.line, &b.r#type, &b.message))
    });
}

pub(crate) fn collect_direct_owner(
    framework: TestFramework,
    warning_files: WarningFiles,
    root: &Path,
    graph: &DepGraph,
    (changed_files, deleted_files, selected_paths): (&[PathBuf], &[PathBuf], &[PathBuf]),
    warnings: &mut Vec<Warning>,
    seen: &mut HashSet<WarningKey>,
) {
    if !graph.resource_diagnostics().is_empty() {
        for file in changed_files
            .iter()
            .chain(deleted_files)
            .chain(selected_paths)
        {
            push_resource_diagnostics_for_framework(
                graph,
                root,
                file,
                Some(framework),
                warnings,
                seen,
            );
        }
        let selected_set: HashSet<&Path> = selected_paths.iter().map(PathBuf::as_path).collect();
        let starts: Vec<NodeId> = changed_files.iter().map(NodeId::file).collect();
        for consumer in graph.reached_diagnostic_consumers(&starts, |p| selected_set.contains(p)) {
            push_resource_diagnostics_for_framework(
                graph,
                root,
                &consumer,
                Some(framework),
                warnings,
                seen,
            );
        }
    }
    group_dynamic_resource_warnings(warnings, Some(framework), warning_files);
}

pub(crate) fn finish_generic(
    (root, graph, starts, test_filter): (&Path, &DepGraph, &[NodeId], &TestFileFilter),
    selected_map: &HashMap<PathBuf, SelectedTest>,
    warnings: &mut Vec<Warning>,
    seen: &mut HashSet<WarningKey>,
    warning_files: WarningFiles,
) {
    if !graph.resource_diagnostics().is_empty() {
        for test_path in selected_map.keys() {
            push_resource_diagnostics_for_framework(graph, root, test_path, None, warnings, seen);
        }
        for consumer in
            graph.reached_diagnostic_consumers(starts, |p| test_filter.is_match(root, p))
        {
            push_resource_diagnostics_for_framework(graph, root, &consumer, None, warnings, seen);
        }
    }
    group_dynamic_resource_warnings(warnings, None, warning_files);
    warnings.sort_by(|a, b| {
        (&a.file, a.line, &a.r#type, &a.message).cmp(&(&b.file, b.line, &b.r#type, &b.message))
    });
}
