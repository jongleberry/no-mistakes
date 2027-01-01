use super::barrel_import_edge::Reachability;
use super::{selects_barrel_exports, BarrelReexportIndex, DepGraph, EdgeKind, NodeId};
use crate::fx::{fx_set, FxHashMap};
use std::collections::{hash_map::Entry, HashSet, VecDeque};
use std::path::PathBuf;

/// Hits carry predecessor nodes and edge kinds, ordered from hit to start.
pub type ReverseDependencyPaths = Vec<(NodeId, Vec<(NodeId, EdgeKind)>)>;

// Each (node, reachability) visit keeps its own predecessors for valid reasons.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub(super) struct Visit<'a> {
    pub(super) node: &'a NodeId,
    pub(super) reachability: Reachability,
}

#[derive(Default)]
pub(super) struct ReverseWalk<'a> {
    pub(super) pending: VecDeque<Visit<'a>>,
    parents: FxHashMap<Visit<'a>, Option<(Visit<'a>, EdgeKind)>>,
    rev_edges: Option<FxHashMap<Visit<'a>, Vec<Visit<'a>>>>,
}

impl<'a> ReverseWalk<'a> {
    pub(super) fn with_reverse_edges() -> Self {
        Self {
            rev_edges: Some(FxHashMap::default()),
            ..Self::default()
        }
    }
    pub(super) fn into_reverse_edges(self) -> FxHashMap<Visit<'a>, Vec<Visit<'a>>> {
        self.rev_edges.unwrap_or_default()
    }
    pub(super) fn enqueue(&mut self, visit: Visit<'a>, parent: Option<(Visit<'a>, EdgeKind)>) {
        if let (Some(rev), Some((prev, _))) = (&mut self.rev_edges, parent) {
            rev.entry(visit).or_default().push(prev);
        }
        if let Entry::Vacant(entry) = self.parents.entry(visit) {
            entry.insert(parent);
            self.pending.push_back(visit);
        }
    }

    fn path(&self, mut visit: Visit<'a>) -> Vec<(NodeId, EdgeKind)> {
        let mut path = Vec::new();
        while let Some((parent, kind)) = self.parents[&visit] {
            path.push((parent.node.clone(), kind));
            visit = parent;
        }
        path
    }
}

impl DepGraph {
    /// Reverse BFS that narrows pure re-exports to the imported symbols.
    /// Vitest also follows eager initialization through those barrels.
    pub fn barrel_aware_reverse_bfs(
        &self,
        start: &NodeId,
        target_files: &HashSet<PathBuf>,
        barrels: &BarrelReexportIndex,
    ) -> ReverseDependencyPaths {
        let mut walk = ReverseWalk::default();
        walk.enqueue(
            Visit {
                node: start,
                reachability: Reachability::Dependency,
            },
            None,
        );
        if self.traces_vitest_initialization() {
            walk.enqueue(
                Visit {
                    node: start,
                    reachability: self.eager_reachability(start),
                },
                None,
            );
        }
        let mut matched = fx_set();
        let mut reachable = Vec::new();
        while let Some(current) = walk.pending.pop_front() {
            if current.node != start
                && matches!(current.node, NodeId::File(path) if target_files.contains(path.as_ref()))
                && matched.insert(current.node)
            {
                reachable.push((current.node.clone(), walk.path(current)));
            }
            self.enqueue_reverse_dependents(current, current.node == start, barrels, &mut walk);
            self.enqueue_barrel_relays(current, barrels, &mut walk);
        }
        reachable
    }

    pub(super) fn enqueue_reverse_dependents<'a>(
        &'a self,
        current: Visit<'a>,
        at_start: bool,
        barrels: &'a BarrelReexportIndex,
        walk: &mut ReverseWalk<'a>,
    ) {
        for (neighbor, kind) in self.dependents_of_node(current.node).into_iter().flatten() {
            if *kind == EdgeKind::RustMod || (*kind == EdgeKind::RustReexport && !at_start) {
                continue;
            }
            let Some(reachability) =
                self.reverse_import_reach(current.reachability, current.node, neighbor, *kind)
            else {
                continue;
            };
            if reachability != Reachability::Initialization && selects_barrel_exports(*kind) {
                if let (NodeId::File(target), NodeId::File(importer)) = (current.node, neighbor) {
                    if barrels.is_pure_reexport(importer, target) {
                        continue;
                    }
                }
            }
            walk.enqueue(
                Visit {
                    node: neighbor,
                    reachability,
                },
                Some((current, *kind)),
            );
        }
    }

    pub(super) fn enqueue_barrel_relays<'a>(
        &'a self,
        current: Visit<'a>,
        barrels: &'a BarrelReexportIndex,
        walk: &mut ReverseWalk<'a>,
    ) {
        let reachability = current.reachability;
        if reachability == Reachability::Initialization {
            return;
        }
        match current.node {
            NodeId::File(target) => {
                for symbol in barrels.reexporters_of(target) {
                    let at_runtime = self
                        .dependencies_of_node(symbol)
                        .into_iter()
                        .flatten()
                        .any(|(_, kind)| *kind == EdgeKind::SymbolReexport);
                    let reachability = match reachability {
                        Reachability::Dependency | Reachability::LoadEffect if at_runtime => {
                            let kind = EdgeKind::SymbolReexport;
                            self.dependency_reach(reachability, current.node, kind)
                        }
                        Reachability::Dependency | Reachability::LoadEffect => {
                            Reachability::Dependency
                        }
                        _ if at_runtime => reachability,
                        _ => continue,
                    };
                    walk.enqueue(
                        Visit {
                            node: symbol,
                            reachability,
                        },
                        Some((current, EdgeKind::SymbolReexport)),
                    );
                }
            }
            NodeId::Symbol { file, .. } => {
                let barrel_node = NodeId::File(file.clone());
                for (neighbor, kind) in self.dependents_of_node(&barrel_node).into_iter().flatten()
                {
                    if *kind == EdgeKind::RustMod {
                        continue;
                    }
                    let Some(reachability) =
                        self.reverse_import_reach(reachability, &barrel_node, neighbor, *kind)
                    else {
                        continue;
                    };
                    let sibling_acts =
                        *kind == EdgeKind::ReactRender && reachability == Reachability::LoadEffect;
                    if selects_barrel_exports(*kind)
                        && !sibling_acts
                        && !matches!(neighbor, NodeId::File(importer) if barrels.triggers_fallback(importer, file))
                    {
                        continue;
                    }
                    walk.enqueue(
                        Visit {
                            node: neighbor,
                            reachability,
                        },
                        Some((current, *kind)),
                    );
                }
            }
            _ => {}
        }
    }
}
