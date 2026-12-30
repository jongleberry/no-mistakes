//! `go test` compiles a package with its own tests, so finding those says nothing
//! about a test elsewhere that starts the program without importing it.
use super::{is_native_source_or_project_change, relative_path, NativeFallbackScope};
use crate::tests::configured_plan_candidates::dependency_selection_edge_admissible;
use crate::tests::TestFramework;
use no_mistakes::codebase::dependencies::graph::{DepGraph, EdgeKind, NodeId};
use std::collections::{BTreeMap, BTreeSet, HashSet};
use std::path::{Path, PathBuf};

/// The changed Go files that a program uses while no test outside their own
/// package and the program's was found, each with the folders of those programs.
pub(super) fn changes_without_outside_test(
    scope: NativeFallbackScope<'_>,
    changed_files: &[PathBuf],
) -> BTreeMap<PathBuf, BTreeSet<PathBuf>> {
    let NativeFallbackScope {
        framework: TestFramework::Go,
        graph: Some(graph),
        root,
        config,
        all_tests,
        sources,
        ..
    } = scope
    else {
        return BTreeMap::new();
    };
    let tests: HashSet<&Path> = all_tests.iter().map(PathBuf::as_path).collect();
    let mut triggers = BTreeMap::new();
    for changed in changed_files {
        let mut folders = BTreeSet::new();
        let is_source = |file: &Path| {
            is_native_source_or_project_change(
                TestFramework::Go,
                root,
                config,
                &relative_path(root, file),
                sources,
            )
        };
        if is_source(changed) {
            folders.extend(programs(graph, changed, &tests));
        }
        // Each embed changes its declaring package. Check for tests outside
        // that package, not outside the asset's (possibly nested) directory.
        for (user, kind) in graph
            .dependents_of_node(&NodeId::file(changed))
            .into_iter()
            .flatten()
        {
            if *kind == EdgeKind::Resource {
                if let Some(file) = user.as_file().filter(|file| is_source(file)) {
                    folders.extend(programs(graph, file, &tests));
                }
            }
        }
        if !folders.is_empty() {
            triggers.insert(changed.clone(), folders);
        }
    }
    triggers
}

/// The folders of the programs that use `changed`, or none once a test shows
/// that its users were followed.
fn programs(graph: &DepGraph, changed: &Path, tests: &HashSet<&Path>) -> BTreeSet<PathBuf> {
    let mut programs = BTreeSet::new();
    let start = NodeId::file(changed);
    let mut seen = HashSet::from([start.clone()]);
    let mut pending = vec![start.clone()];
    while let Some(node) = pending.pop() {
        if let Some(file) = node.as_file() {
            let in_program = graph.in_go_main_package(file);
            if tests.contains(file) {
                if !in_program && file.parent() != changed.parent() {
                    return BTreeSet::new();
                }
            } else if in_program {
                programs.extend(file.parent().map(Path::to_path_buf));
            }
        }
        for (user, kind) in graph.dependents_of_node(&node).into_iter().flatten() {
            // A type that happens to fit an interface does not use its file.
            if *kind != EdgeKind::GoImplements
                && dependency_selection_edge_admissible(*kind, node == start)
                && seen.insert(user.clone())
            {
                pending.push(user.clone());
            }
        }
    }
    programs
}

pub(super) fn cause(root: &Path, triggers: &BTreeMap<PathBuf, BTreeSet<PathBuf>>) -> String {
    let programs: BTreeSet<_> = triggers.values().flatten().collect();
    if programs.is_empty() {
        return String::new();
    }
    let names: Vec<_> = programs
        .into_iter()
        .map(|folder| match relative_path(root, folder).as_str() {
            "" => "`.`".to_owned(),
            folder => format!("`{folder}`"),
        })
        .collect();
    format!(
        ", because a test can start the program in {} without importing it",
        names.join(", ")
    )
}
