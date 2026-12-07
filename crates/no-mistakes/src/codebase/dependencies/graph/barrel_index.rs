use super::{DepGraph, EdgeKind, FileNode, NodeId};
use crate::fx::{fx_map, fx_set, FxHashMap, FxHashSet};
use std::collections::{HashSet, VecDeque};
use std::path::PathBuf;

/// Summarizes pure barrel re-export edges in a [`DepGraph`] built with
/// `symbol_import_selectors: true`.
pub struct BarrelReexportIndex {
    reexports: FxHashMap<(FileNode, FileNode), Vec<NodeId>>,
    target_reexporters: FxHashMap<FileNode, Vec<NodeId>>,
    barrel_symbols: FxHashMap<FileNode, Vec<NodeId>>,
    non_barrel_edges: FxHashSet<(FileNode, FileNode)>,
}

impl BarrelReexportIndex {
    pub fn from_graph(graph: &DepGraph) -> Self {
        let mut reexports: FxHashMap<(FileNode, FileNode), Vec<NodeId>> = fx_map();
        let mut target_reexporters: FxHashMap<FileNode, Vec<NodeId>> = fx_map();
        let mut barrel_symbols: FxHashMap<FileNode, Vec<NodeId>> = fx_map();
        let mut non_barrel_edges: FxHashSet<(FileNode, FileNode)> = fx_set();

        for edge in graph.traversal_edges().edges() {
            match edge.kind {
                EdgeKind::SymbolReexport | EdgeKind::SymbolTypeReexport => {
                    if let (
                        NodeId::Symbol { file: barrel, .. },
                        NodeId::Symbol { file: target, .. },
                    ) = (&edge.from, &edge.to)
                    {
                        let key = (barrel.clone(), target.clone());
                        reexports.entry(key).or_default().push(edge.from.clone());
                        target_reexporters
                            .entry(target.clone())
                            .or_default()
                            .push(edge.from.clone());
                        barrel_symbols
                            .entry(barrel.clone())
                            .or_default()
                            .push(edge.from.clone());
                    }
                }
                EdgeKind::SymbolImport | EdgeKind::SymbolTypeImport => {
                    if let (NodeId::File(importer), NodeId::Symbol { file: target, .. }) =
                        (&edge.from, &edge.to)
                    {
                        non_barrel_edges.insert((importer.clone(), target.clone()));
                    }
                }
                EdgeKind::SymbolImportUnknown => {
                    if let (NodeId::File(importer), NodeId::File(target)) = (&edge.from, &edge.to) {
                        non_barrel_edges.insert((importer.clone(), target.clone()));
                    }
                }
                _ => {}
            }
        }

        for list in reexports
            .values_mut()
            .chain(target_reexporters.values_mut())
            .chain(barrel_symbols.values_mut())
        {
            list.sort();
            list.dedup();
        }

        Self {
            reexports,
            target_reexporters,
            barrel_symbols,
            non_barrel_edges,
        }
    }

    pub fn is_empty(&self) -> bool {
        self.reexports.is_empty()
    }

    pub fn is_pure_reexport(&self, barrel: &FileNode, target: &FileNode) -> bool {
        let key = (barrel.clone(), target.clone());
        !self.non_barrel_edges.contains(&key) && self.reexports.contains_key(&key)
    }

    pub fn reexporters_of(&self, target: &FileNode) -> &[NodeId] {
        self.target_reexporters
            .get(target)
            .map(Vec::as_slice)
            .unwrap_or_default()
    }

    pub fn barrel_reexport_symbols(&self, barrel: &FileNode) -> &[NodeId] {
        self.barrel_symbols
            .get(barrel)
            .map(Vec::as_slice)
            .unwrap_or_default()
    }
}

pub fn is_barrel_import_edge(kind: EdgeKind) -> bool {
    matches!(
        kind,
        EdgeKind::Import
            | EdgeKind::TypeImport
            | EdgeKind::WorkspaceImport
            | EdgeKind::WorkspaceTypeImport
    )
}

impl DepGraph {
    pub fn barrel_reexport_index(&self) -> BarrelReexportIndex {
        BarrelReexportIndex::from_graph(self)
    }

    /// Forward reachability from `starts` that narrows pure barrel re-exports
    /// to the exports actually imported by consumers.
    pub fn barrel_aware_reachable_files(&self, starts: &[NodeId]) -> HashSet<PathBuf> {
        let barrels = self.barrel_reexport_index();
        let mut queue = VecDeque::new();
        let mut visited: HashSet<NodeId> = HashSet::new();
        let mut files: HashSet<PathBuf> = HashSet::new();

        for start in starts {
            if visited.insert(start.clone()) {
                queue.push_back(start.clone());
            }
        }

        while let Some(current) = queue.pop_front() {
            if let Some(path) = current.as_file() {
                files.insert(path.to_path_buf());
            }
            match &current {
                NodeId::File(current_file) => {
                    if let Some(neighbors) = self.dependencies_of_node(&current) {
                        for (neighbor, kind) in neighbors {
                            if is_barrel_import_edge(*kind) {
                                if let NodeId::File(target_file) = neighbor {
                                    if barrels.is_pure_reexport(current_file, target_file) {
                                        continue;
                                    }
                                }
                            }
                            if *kind == EdgeKind::SymbolImportUnknown {
                                if let NodeId::File(target_file) = neighbor {
                                    for sym in barrels.barrel_reexport_symbols(target_file) {
                                        if visited.insert(sym.clone()) {
                                            queue.push_back(sym.clone());
                                        }
                                    }
                                }
                            }
                            if visited.insert(neighbor.clone()) {
                                queue.push_back(neighbor.clone());
                            }
                        }
                    }
                }
                NodeId::Symbol { file, .. } => {
                    let mut has_reexport = false;
                    if let Some(neighbors) = self.dependencies_of_node(&current) {
                        for (neighbor, kind) in neighbors {
                            if matches!(
                                kind,
                                EdgeKind::SymbolReexport | EdgeKind::SymbolTypeReexport
                            ) {
                                has_reexport = true;
                                if visited.insert(neighbor.clone()) {
                                    queue.push_back(neighbor.clone());
                                }
                            }
                        }
                    }
                    if !has_reexport {
                        let owner = NodeId::File(file.clone());
                        if visited.insert(owner.clone()) {
                            queue.push_back(owner);
                        }
                    }
                }
                _ => {
                    if let Some(neighbors) = self.dependencies_of_node(&current) {
                        for (neighbor, _) in neighbors {
                            if visited.insert(neighbor.clone()) {
                                queue.push_back(neighbor.clone());
                            }
                        }
                    }
                }
            }
        }

        files
    }
}

#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
#[path = "barrel_index_tests.rs"]
mod tests;
