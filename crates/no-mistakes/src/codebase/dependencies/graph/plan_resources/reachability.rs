use super::super::barrel_import_edge::Reachability;
use super::super::barrel_reverse_bfs::{ReverseWalk, Visit};
use super::super::{selects_barrel_exports, BarrelReexportIndex, DepGraph, EdgeKind, NodeId};
use crate::codebase::ts_resources::ResourceDiagnosticKind::UnreadableHtmlBundle;
use crate::fx::fx_set;
use std::collections::HashSet;
use std::path::{Path, PathBuf};

impl DepGraph {
    /// Non-global files that carry at least one resource diagnostic that
    /// reaches a file satisfying `is_target` and is reverse-reachable from
    /// `starts`. Hoists the barrel index once across all checks.
    pub fn reached_diagnostic_consumers(
        &self,
        starts: &[NodeId],
        is_target: impl Fn(&Path) -> bool,
    ) -> Vec<PathBuf> {
        if starts.is_empty() || self.resource_diagnostics().is_empty() {
            return Vec::new();
        }
        let targets: HashSet<PathBuf> = self
            .resource_diagnostics()
            .iter()
            .filter(|diagnostic| diagnostic.kind != UnreadableHtmlBundle)
            .map(|diagnostic| diagnostic.consumer.clone())
            .collect();
        if targets.is_empty() {
            return Vec::new();
        }
        let barrels = self.barrel_reexport_index();
        let mut start_set = fx_set();
        start_set.extend(starts);
        let mut reached = HashSet::new();
        self.reverse_walk_until(starts, &start_set, &barrels, |path| {
            if targets.contains(path) {
                reached.insert(path.to_path_buf());
                if reached.len() == targets.len() {
                    return true;
                }
            }
            false
        });
        let mut result: Vec<PathBuf> = reached
            .into_iter()
            .filter(|consumer| {
                if is_target(consumer) {
                    return true;
                }
                let node = NodeId::file(consumer);
                let mut single = fx_set();
                single.insert(&node);
                let mut hit = false;
                self.reverse_walk_until(std::slice::from_ref(&node), &single, &barrels, |path| {
                    if path != consumer.as_path() && is_target(path) {
                        hit = true;
                        true
                    } else {
                        false
                    }
                });
                hit
            })
            .collect();
        result.sort();
        result
    }

    fn reverse_walk_until<'a>(
        &'a self,
        starts: &'a [NodeId],
        start_set: &crate::fx::FxHashSet<&'a NodeId>,
        barrels: &'a BarrelReexportIndex,
        mut on_file: impl FnMut(&Path) -> bool,
    ) {
        let mut walk = ReverseWalk::default();
        for start in starts {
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
        }
        while let Some(current) = walk.pending.pop_front() {
            if let NodeId::File(path) = current.node {
                if on_file(path.as_ref()) {
                    return;
                }
            }
            for (neighbor, kind) in self.dependents_of_node(current.node).into_iter().flatten() {
                if *kind == EdgeKind::RustMod
                    || (*kind == EdgeKind::RustReexport && !start_set.contains(current.node))
                {
                    continue;
                }
                let Some(reachability) =
                    self.reverse_import_reach(current.reachability, current.node, neighbor, *kind)
                else {
                    continue;
                };
                if reachability != Reachability::Initialization && selects_barrel_exports(*kind) {
                    if let (NodeId::File(target), NodeId::File(importer)) = (current.node, neighbor)
                    {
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
            self.enqueue_barrel_relays(current, barrels, &mut walk);
        }
    }
}
