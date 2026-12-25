use super::barrel_import_edge::loads_target;
use super::{selects_barrel_exports, BarrelReexportIndex, DepGraph, EdgeKind, FileNode, NodeId};
use std::collections::{HashSet, VecDeque};
use std::path::PathBuf;

/// Files that `starts` reach, and the modules they load without using them.
#[derive(Default)]
struct ForwardWalk {
    pending: VecDeque<NodeId>,
    visited: HashSet<NodeId>,
    loaded: VecDeque<NodeId>,
    only_loaded: HashSet<NodeId>,
}

impl ForwardWalk {
    fn enqueue(&mut self, node: &NodeId) {
        if self.visited.insert(node.clone()) {
            self.pending.push_back(node.clone());
        }
    }

    fn enqueue_loaded(&mut self, node: &NodeId) {
        if self.only_loaded.insert(node.clone()) {
            self.loaded.push_back(node.clone());
        }
    }
}

impl DepGraph {
    /// Forward reachability from `starts` that narrows pure barrel re-exports
    /// to the exports actually imported by consumers.
    pub fn barrel_aware_reachable_files(&self, starts: &[NodeId]) -> HashSet<PathBuf> {
        let barrels = self.barrel_reexport_index();
        let mut walk = ForwardWalk::default();
        let mut files: HashSet<PathBuf> = HashSet::new();
        for start in starts {
            walk.enqueue(start);
            // A start file is not reached through an import, so its own relay
            // symbols are not looked up as someone else's target.
            if let NodeId::File(file) = start {
                for symbol in barrels.barrel_reexport_symbols(file) {
                    walk.enqueue(symbol);
                }
            }
        }
        loop {
            if let Some(current) = walk.pending.pop_front() {
                if let Some(path) = current.as_file() {
                    files.insert(path.to_path_buf());
                }
                self.enqueue_used(&current, &barrels, &mut walk);
            } else if let Some(current) = walk.loaded.pop_front() {
                self.enqueue_loaded(&current, &mut walk);
            } else {
                return files;
            }
        }
    }

    fn enqueue_used(
        &self,
        current: &NodeId,
        barrels: &BarrelReexportIndex,
        walk: &mut ForwardWalk,
    ) {
        match current {
            NodeId::File(file) => self.enqueue_used_by_file(current, file, barrels, walk),
            NodeId::Symbol { file, .. } => {
                let mut has_reexport = false;
                for (neighbor, kind) in self.dependencies_of_node(current).into_iter().flatten() {
                    if matches!(
                        kind,
                        EdgeKind::SymbolReexport | EdgeKind::SymbolTypeReexport
                    ) {
                        has_reexport = true;
                        walk.enqueue(neighbor);
                    } else if *kind == EdgeKind::HttpCall {
                        walk.enqueue(neighbor);
                    }
                }
                for intermediate in barrels.intermediate_barrels_for(current) {
                    walk.enqueue(&NodeId::File(intermediate.clone()));
                }
                // A pure barrel is reached through the names it re-exports.
                // A mixed module has code of its own, so the file stays on
                // the path the reverse walk already used.
                let pure_file = barrels
                    .pure_barrel_files
                    .as_ref()
                    .is_none_or(|pure| pure.contains(file));
                if !has_reexport || !pure_file {
                    walk.enqueue(&NodeId::File(file.clone()));
                }
            }
            _ => {
                for (neighbor, _) in self.dependencies_of_node(current).into_iter().flatten() {
                    walk.enqueue(neighbor);
                }
            }
        }
    }

    fn enqueue_used_by_file(
        &self,
        current: &NodeId,
        file: &FileNode,
        barrels: &BarrelReexportIndex,
        walk: &mut ForwardWalk,
    ) {
        for (neighbor, kind) in self.dependencies_of_node(current).into_iter().flatten() {
            if *kind == EdgeKind::SymbolImportUnknown {
                continue;
            }
            if let NodeId::File(target) = neighbor {
                if selects_barrel_exports(*kind) && barrels.is_pure_reexport(file, target) {
                    continue;
                }
                if !selects_barrel_exports(*kind) || barrels.triggers_fallback(file, target) {
                    for symbol in barrels.barrel_reexport_symbols(target) {
                        walk.enqueue(symbol);
                    }
                } else if *kind == EdgeKind::ReactRender {
                    for symbol in barrels.barrel_reexport_symbols(target) {
                        walk.enqueue_loaded(symbol);
                    }
                }
            }
            walk.enqueue(neighbor);
        }
    }

    /// The reverse walk keeps a page when a sibling component acts on load, so
    /// that sibling and what it uses count as reached here too.
    fn enqueue_loaded(&self, current: &NodeId, walk: &mut ForwardWalk) {
        if self.acts_on_load(current) {
            walk.enqueue(current);
            return;
        }
        for (neighbor, kind) in self.dependencies_of_node(current).into_iter().flatten() {
            match neighbor {
                NodeId::Symbol { file, .. } if *kind == EdgeKind::SymbolReexport => {
                    walk.enqueue_loaded(neighbor);
                    walk.enqueue_loaded(&NodeId::File(file.clone()));
                }
                NodeId::File(_) if loads_target(*kind) => walk.enqueue_loaded(neighbor),
                _ => {}
            }
        }
    }
}
