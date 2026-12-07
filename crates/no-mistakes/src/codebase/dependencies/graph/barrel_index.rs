use super::{DepGraph, EdgeKind, FileNode, NodeId};
use crate::fx::{fx_map, fx_set, FxHashMap, FxHashSet};

/// Summarizes pure barrel re-export edges in a [`DepGraph`] built with
/// `symbol_import_selectors: true`.
pub struct BarrelReexportIndex {
    reexports: FxHashMap<(FileNode, FileNode), Vec<NodeId>>,
    target_reexporters: FxHashMap<FileNode, Vec<NodeId>>,
    barrel_symbols: FxHashMap<FileNode, Vec<NodeId>>,
    non_barrel_edges: FxHashSet<(FileNode, FileNode)>,
    unknown_edges: FxHashSet<(FileNode, FileNode)>,
    star_relay_edges: FxHashSet<(FileNode, FileNode)>,
}

impl BarrelReexportIndex {
    pub fn from_graph(graph: &DepGraph) -> Self {
        let mut reexports: FxHashMap<(FileNode, FileNode), Vec<NodeId>> = fx_map();
        let mut target_reexporters: FxHashMap<FileNode, Vec<NodeId>> = fx_map();
        let mut barrel_symbols: FxHashMap<FileNode, Vec<NodeId>> = fx_map();
        let mut non_barrel_edges: FxHashSet<(FileNode, FileNode)> = fx_set();
        let mut unknown_edges: FxHashSet<(FileNode, FileNode)> = fx_set();
        let mut barrel_targets: FxHashMap<FileNode, FxHashSet<FileNode>> = fx_map();
        let mut file_imports: Vec<(FileNode, FileNode)> = Vec::new();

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
                        barrel_targets
                            .entry(barrel.clone())
                            .or_default()
                            .insert(target.clone());
                    }
                }
                kind if is_barrel_import_edge(kind) => {
                    if let (NodeId::File(importer), NodeId::File(target)) = (&edge.from, &edge.to) {
                        file_imports.push((importer.clone(), target.clone()));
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
                        unknown_edges.insert((importer.clone(), target.clone()));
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

        let mut star_relay_edges: FxHashSet<(FileNode, FileNode)> = fx_set();
        for (importer, barrel) in file_imports {
            if let (Some(imp_targets), Some(barrel_tgts)) =
                (barrel_targets.get(&importer), barrel_targets.get(&barrel))
            {
                if imp_targets.iter().any(|t| barrel_tgts.contains(t)) {
                    star_relay_edges.insert((importer, barrel));
                }
            }
        }

        Self {
            reexports,
            target_reexporters,
            barrel_symbols,
            non_barrel_edges,
            unknown_edges,
            star_relay_edges,
        }
    }

    pub fn is_empty(&self) -> bool {
        self.reexports.is_empty()
    }

    pub fn is_pure_reexport(&self, barrel: &FileNode, target: &FileNode) -> bool {
        let key = (barrel.clone(), target.clone());
        !self.non_barrel_edges.contains(&key) && self.reexports.contains_key(&key)
    }

    pub fn has_any_symbol_edge(&self, importer: &FileNode, target: &FileNode) -> bool {
        let key = (importer.clone(), target.clone());
        self.non_barrel_edges.contains(&key)
            || self.reexports.contains_key(&key)
            || self.star_relay_edges.contains(&key)
    }

    pub fn has_unknown_import(&self, importer: &FileNode, target: &FileNode) -> bool {
        self.unknown_edges
            .contains(&(importer.clone(), target.clone()))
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
}

#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
#[path = "barrel_index_tests.rs"]
mod tests;
