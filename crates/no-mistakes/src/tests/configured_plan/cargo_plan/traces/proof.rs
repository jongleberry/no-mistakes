//! What a changed source file needs before a plan may narrow to its traces.
use super::{dependency_selection_edge_admissible, CargoPlanView};
use no_mistakes::codebase::dependencies::graph::rust_test_facts::RustTestFacts;
use no_mistakes::codebase::dependencies::graph::{DepGraph, NodeId};
use no_mistakes::fx::{FxHashMap, PathSet};
use std::collections::VecDeque;
use std::path::{Path, PathBuf};

pub(super) struct Proof<'a> {
    facts: &'a RustTestFacts,
    graph: &'a DepGraph,
    view: &'a CargoPlanView,
    /// Per changed file: what every link reaches, and what named links reach.
    reach: FxHashMap<PathBuf, (PathSet, PathSet)>,
    integration: FxHashMap<PathBuf, bool>,
    /// Changed files that had a unit test, or a test that mounts the file,
    /// turned down.
    pub(super) unit_only: PathSet,
}

impl<'a> Proof<'a> {
    pub(super) fn new(
        facts: &'a RustTestFacts,
        graph: &'a DepGraph,
        view: &'a CargoPlanView,
    ) -> Self {
        Proof {
            facts,
            graph,
            view,
            reach: Default::default(),
            integration: Default::default(),
            unit_only: Default::default(),
        }
    }

    /// Whether selecting `test` shows that the users of `changed` were found.
    pub(super) fn proves(&mut self, test: &Path, changed: &Path) -> bool {
        let facts = self.facts;
        if facts.proves_nothing(test) || facts.stands_in(changed) {
            return false;
        }
        // A source file's inline tests say nothing about the tests of its users.
        if test == changed {
            return !facts.source_with_tests(changed);
        }
        if let Some(package) = facts.owner(changed) {
            if facts.is_source_file(changed)
                && (facts.unit_test_of(test, package) || facts.mounts(test, changed))
                && self.has_integration_tests(package)
            {
                self.unit_only.insert(changed.to_path_buf());
                return false;
            }
        }
        !self.guesses(test, changed)
    }

    /// Whether only links that add tests lead from `changed` to `test`. Such a
    /// test is selected, and must not be a reason to leave others out.
    pub(super) fn guesses(&mut self, test: &Path, changed: &Path) -> bool {
        let (all, named) = self.reach(changed);
        all.contains(test) && !named.contains(test)
    }

    /// Every file that uses `changed`, through any link.
    pub(super) fn users(&mut self, changed: &Path) -> &PathSet {
        &self.reach(changed).0
    }

    fn reach(&mut self, changed: &Path) -> &(PathSet, PathSet) {
        let (facts, graph) = (self.facts, self.graph);
        self.reach.entry(changed.to_path_buf()).or_insert_with(|| {
            (
                dependents(facts, graph, changed, true),
                dependents(facts, graph, changed, false),
            )
        })
    }

    /// Whether the plan could run an integration test of `package`.
    fn has_integration_tests(&mut self, package: &Path) -> bool {
        let (facts, view) = (self.facts, self.view);
        let targets = &view.filtered_discovered.targets_by_path;
        *self
            .integration
            .entry(package.to_path_buf())
            .or_insert_with(|| {
                view.candidate_test_set.iter().any(|path| {
                    facts.integration_test_of(path, package)
                        && targets.get(path).is_some_and(|t| !t.is_empty())
                })
            })
    }
}

/// The files that use `changed`. With `every_link` false, the links that only
/// add tests are left out: re-exports, globs and conditional imports.
fn dependents(
    facts: &RustTestFacts,
    graph: &DepGraph,
    changed: &Path,
    every_link: bool,
) -> PathSet {
    let start = NodeId::file(changed);
    let mut found = PathSet::default();
    let mut visited = crate::fx::FxHashSet::default();
    visited.insert(start.clone());
    let mut queue = VecDeque::from([start]);
    while let Some(node) = queue.pop_front() {
        let Some(neighbors) = graph.dependents_of_node(&node) else {
            continue;
        };
        for (neighbor, kind) in neighbors {
            let at_start = every_link && node.as_file() == Some(changed);
            let added = node
                .as_file()
                .zip(neighbor.as_file())
                .is_some_and(|(used, user)| facts.added_link(used, user));
            if !dependency_selection_edge_admissible(*kind, at_start) || (added && !every_link) {
                continue;
            }
            if visited.insert(neighbor.clone()) {
                found.extend(neighbor.as_file().map(Path::to_path_buf));
                queue.push_back(neighbor.clone());
            }
        }
    }
    found
}

/// Integration tests can run a binary without naming any source file. Returns
/// the packages whose binary uses `changed` while none of their integration
/// tests is in `reached`, the tests that more than a guess leads to. A test that
/// mounts `changed` does not count: it runs its own copy.
pub(super) fn untested_binaries(
    facts: &RustTestFacts,
    users: &PathSet,
    changed: &Path,
    reached: &[PathBuf],
) -> Vec<PathBuf> {
    let mut packages: Vec<_> = users
        .iter()
        .map(PathBuf::as_path)
        .chain([changed])
        .filter_map(|file| facts.binary_entry_package(file))
        .filter(|package| {
            facts.has_integration_tests(package)
                && !reached.iter().any(|test| {
                    facts.integration_test_of(test, package) && !facts.mounts(test, changed)
                })
        })
        .map(Path::to_path_buf)
        .collect();
    packages.sort_unstable();
    packages.dedup();
    packages
}
