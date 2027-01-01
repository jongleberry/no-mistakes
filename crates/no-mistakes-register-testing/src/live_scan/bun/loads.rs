//! Static dependencies initialize before the importing file's body. Later
//! loads inherit the registrations active at the load, including in callees.
use super::{Cuts, DepGraph, NodeId, Path, PathBuf};
use no_mistakes_core::codebase::dependencies::graph::EdgeKind;
use no_mistakes_rules_testing::test_no_unmocked_dynamic_imports::TestFacts;
use std::collections::{BTreeSet, HashSet};

#[derive(Clone, Default, PartialEq, Eq, PartialOrd, Ord)]
pub(super) struct Modules {
    certain: BTreeSet<PathBuf>,
    pub(super) possible: BTreeSet<PathBuf>,
}

impl Modules {
    pub(super) fn uncertain(&self) -> bool {
        self.certain != self.possible
    }

    fn selected(&self, probe: bool) -> &BTreeSet<PathBuf> {
        if probe {
            &self.possible
        } else {
            &self.certain
        }
    }

    pub(super) fn extend(&mut self, other: Self) {
        self.certain.extend(other.certain);
        self.possible.extend(other.possible);
    }
}

impl Cuts {
    pub(in super::super) fn setup_modules(&self) -> &BTreeSet<PathBuf> {
        self.setup.selected(self.probe)
    }

    pub(in super::super) fn test_modules(&self) -> Option<&BTreeSet<PathBuf>> {
        self.local_modules.as_ref().map(|m| m.selected(self.probe))
    }

    pub(super) fn modules(
        &self,
        file: &Path,
        facts: &TestFacts,
        graph: &DepGraph,
        resolve: &dyn Fn(&[String]) -> HashSet<PathBuf>,
    ) -> Modules {
        let mut modules = Modules::default();
        let runtime = Some(graph.test_runtime_overlay());
        let edges = graph.test_runtime_edges(runtime);
        let root = NodeId::file(file);
        let kinds = super::super::reachable::load_kinds();
        let mut early = Vec::new();
        let mut late = HashSet::new();
        for (child, kind) in edges.forward_neighbors(&root).into_iter().flatten() {
            if matches!(kind, EdgeKind::Import | EdgeKind::WorkspaceImport) {
                early.push(child.clone());
            } else if kinds.contains(kind) {
                late.insert(child.clone());
            }
        }
        for probe in [false, true] {
            let blocked: Vec<_> = self
                .blocked
                .iter()
                .filter(|p| !probe || !self.conditional.contains(*p))
                .cloned()
                .collect();
            let out = if probe {
                &mut modules.possible
            } else {
                &mut modules.certain
            };
            out.insert(file.to_owned());
            // A static helper initializes now, but its nested runtime loads
            // may execute later. Keep the static chain in both projections.
            let mut early_cuts = blocked.clone();
            if !probe && !early.is_empty() && !facts.bun.registrations.is_empty() {
                let excluded = HashSet::from_iter(blocked.iter().cloned());
                let static_deps = graph.test_runtime_deps(
                    runtime,
                    std::slice::from_ref(&root),
                    &[EdgeKind::Import, EdgeKind::WorkspaceImport].into(),
                    None,
                    Some(&excluded),
                );
                out.extend(
                    static_deps
                        .iter()
                        .filter_map(|entry| entry.node.as_file().map(Path::to_owned)),
                );
                early_cuts.extend(resolve(&facts.bun.deferred_names(true)));
            }
            out.extend(graph.import_sources_excluding(&early, None, runtime, &early_cuts));
            let mut remaining = late.clone();
            for (name, position, conditional) in &facts.bun.loads {
                let targets: Vec<_> = resolve(std::slice::from_ref(name))
                    .iter()
                    .map(NodeId::file)
                    .filter(|node| late.contains(node))
                    .collect();
                for target in &targets {
                    remaining.remove(target);
                }
                if targets.is_empty() || (*conditional && !probe) {
                    continue;
                }
                let Some(active) = facts.bun.covered(position, !probe, resolve) else {
                    continue;
                };
                let mut cuts = blocked.clone();
                cuts.extend(active);
                out.extend(graph.import_sources_excluding(&targets, None, runtime, &cuts));
            }
            // Without a placement a loader may run on either side of a local mock.
            if probe || facts.bun.registrations.is_empty() {
                out.extend(graph.import_sources_excluding(
                    &Vec::from_iter(remaining),
                    None,
                    runtime,
                    &blocked,
                ));
            }
        }
        modules
    }
}
