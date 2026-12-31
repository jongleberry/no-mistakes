use no_mistakes_core::codebase::dependencies::graph::{DepGraph, NodeId};
use no_mistakes_core::codebase::test_filter::TestFileFilter;
use no_mistakes_core::tests::{
    group_dynamic_resource_warnings, push_resource_diagnostics_for_framework, warning_key,
    SelectedTest, TestFramework, Warning, WarningFiles, WarningKey,
};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::{Path, PathBuf};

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
        for test_path in selected_map.keys() {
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
    files: impl Iterator<Item = impl AsRef<Path>>,
    warnings: &mut Vec<Warning>,
    seen: &mut HashSet<WarningKey>,
) {
    for file in files {
        push_resource_diagnostics_for_framework(
            graph,
            root,
            file.as_ref(),
            Some(framework),
            warnings,
            seen,
        );
    }
    group_dynamic_resource_warnings(warnings, Some(framework), warning_files);
}

pub(crate) fn finish_generic(
    (root, graph, changed_files, test_filter): (&Path, &DepGraph, &[PathBuf], &TestFileFilter),
    selected_map: &HashMap<PathBuf, SelectedTest>,
    warnings: &mut Vec<Warning>,
    seen: &mut HashSet<WarningKey>,
    warning_files: WarningFiles,
) {
    if !graph.resource_diagnostics().is_empty() {
        for test_path in selected_map.keys() {
            push_resource_diagnostics_for_framework(graph, root, test_path, None, warnings, seen);
        }
        let starts: Vec<NodeId> = changed_files.iter().map(NodeId::file).collect();
        for consumer in
            graph.reached_diagnostic_consumers(&starts, |p| test_filter.is_match(root, p))
        {
            push_resource_diagnostics_for_framework(graph, root, &consumer, None, warnings, seen);
        }
    }
    group_dynamic_resource_warnings(warnings, None, warning_files);
    warnings.sort_by(|a, b| {
        (&a.file, a.line, &a.r#type, &a.message).cmp(&(&b.file, b.line, &b.r#type, &b.message))
    });
}
