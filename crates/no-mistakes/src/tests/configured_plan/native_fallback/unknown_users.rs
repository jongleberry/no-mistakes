// no-mistakes-disable-file test-correspondence: production module for the tests subcommand under src/tests/
use crate::tests::configured_plan_candidates::dependency_selection_edge_admissible;
use no_mistakes::codebase::dependencies::graph::{DepGraph, NodeId};
use no_mistakes::codebase::ts_source::SourceStore;
use std::collections::{BTreeMap, BTreeSet, HashSet};
use std::path::{Path, PathBuf};

/// Where the graph is known to miss tests. A test traced through such a file
/// does not prove that every affected test was found.
#[derive(Clone, Copy)]
pub(in crate::tests::configured_plan) struct UnknownUsers<'a> {
    pub(in crate::tests::configured_plan) graph: &'a DepGraph,
    pub(in crate::tests::configured_plan) sources: &'a SourceStore,
}

impl UnknownUsers<'_> {
    /// The files whose users are not all known among `changed` and the files
    /// that use it. Each can lie in another package than `changed`.
    pub(super) fn reached_by(self, changed: &Path) -> BTreeSet<PathBuf> {
        let mut reached = BTreeSet::new();
        let unknown = match self.sources.unknown_fixture_users() {
            Some(unknown) if !unknown.is_empty() => unknown,
            _ => return reached,
        };
        let start = NodeId::file(changed);
        let mut seen = HashSet::from([start.clone()]);
        let mut pending = vec![start.clone()];
        while let Some(node) = pending.pop() {
            reached.extend(node.as_file().and_then(|path| unknown.get(path)).cloned());
            let dependents = self.graph.dependents_of_node(&node).into_iter().flatten();
            for (dependent, kind) in dependents {
                if dependency_selection_edge_admissible(*kind, node == start)
                    && seen.insert(dependent.clone())
                {
                    pending.push(dependent.clone());
                }
            }
        }
        reached
    }
}

pub(super) fn cause(
    root: &Path,
    triggers: &BTreeMap<PathBuf, BTreeSet<PathBuf>>,
    files: crate::tests::WarningFiles,
) -> String {
    let unknown: BTreeSet<_> = triggers.values().flatten().collect();
    if unknown.is_empty() {
        return String::new();
    }
    let names = files.paths(root, unknown.into_iter());
    format!(" because not every test that uses {names} is known")
}

/// Index the borrowed test paths once for all changes in this selection.
pub(super) fn supplemental_only(
    scope: super::NativeFallbackScope<'_>,
) -> impl Fn(&Path) -> bool + '_ {
    use crate::tests::TestFramework;
    let index = scope
        .graph
        .filter(|_| {
            matches!(
                scope.framework,
                TestFramework::Python
                    | TestFramework::Java
                    | TestFramework::Kotlin
                    | TestFramework::Php
            )
        })
        .map(|graph| {
            let tests = scope.all_tests.iter().map(PathBuf::as_path).collect();
            (graph, tests)
        });
    move |changed| {
        // Class support files have no runnable self target. A parsed user
        // counts as a trace here. Untraced changes still fall back in scope.
        if matches!(
            scope.framework,
            TestFramework::Java | TestFramework::Kotlin | TestFramework::Php
        ) && scope.discovered.support.contains(changed)
        {
            return false;
        }
        index
            .as_ref()
            .is_some_and(|(graph, tests)| relies_on_parsed_references(graph, tests, changed))
    }
}

/// Parsed references add candidates, but cannot rule out dynamic users.
/// Keep the module fallback unless an ordinary path also reaches a test.
fn relies_on_parsed_references(
    graph: &DepGraph,
    tests: &no_mistakes::fx::FxHashSet<&Path>,
    changed: &Path,
) -> bool {
    let start = NodeId::file(changed);
    let mut seen = HashSet::from([start.clone()]);
    let mut pending = vec![start.clone()];
    let mut supplemental = false;
    while let Some(node) = pending.pop() {
        if node.as_file().is_some_and(|file| tests.contains(file)) {
            return false;
        }
        if node
            .as_file()
            .is_some_and(|file| graph.possible_kotlin_callers(file).next().is_some())
        {
            supplemental = true;
        }
        for (dependent, kind) in graph.dependents_of_node(&node).into_iter().flatten() {
            if !dependency_selection_edge_admissible(*kind, node == start) {
                continue;
            }
            if graph.is_supplemental_reference(dependent, &node, *kind) {
                supplemental = true;
            } else if seen.insert(dependent.clone()) {
                pending.push(dependent.clone());
            }
        }
    }
    supplemental
}
