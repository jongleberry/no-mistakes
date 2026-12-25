use super::{DepGraph, EdgeKind, FileNode, NodeId};
use crate::fx::{fx_map, fx_set, FxHashMap, FxHashSet};

/// Summarizes barrel re-export edges in a [`DepGraph`].
pub struct BarrelReexportIndex {
    reexports: FxHashMap<(FileNode, FileNode), Vec<NodeId>>,
    target_reexporters: FxHashMap<FileNode, Vec<NodeId>>,
    barrel_symbols: FxHashMap<FileNode, Vec<NodeId>>,
    symbol_intermediate_barrels: FxHashMap<NodeId, Vec<FileNode>>,
    non_barrel_edges: FxHashSet<(FileNode, FileNode)>,
    unknown_edges: FxHashSet<(FileNode, FileNode)>,
    side_effect_imports: FxHashSet<(FileNode, FileNode)>,
    star_relay_edges: FxHashSet<(FileNode, FileNode)>,
    mixed_reexports: FxHashSet<(FileNode, FileNode)>,
    pub(super) pure_barrel_files: Option<FxHashSet<FileNode>>,
    has_http_owners: bool,
}

impl BarrelReexportIndex {
    pub fn from_graph(graph: &DepGraph) -> Self {
        let mut reexports: FxHashMap<(FileNode, FileNode), Vec<NodeId>> = fx_map();
        let mut target_reexporters: FxHashMap<FileNode, Vec<NodeId>> = fx_map();
        let mut barrel_symbols: FxHashMap<FileNode, Vec<NodeId>> = fx_map();
        let mut symbol_intermediate_barrels: FxHashMap<NodeId, Vec<FileNode>> = fx_map();
        let mut non_barrel_edges: FxHashSet<(FileNode, FileNode)> = fx_set();
        let mut unknown_edges: FxHashSet<(FileNode, FileNode)> = fx_set();
        let mut mixed_reexports: FxHashSet<(FileNode, FileNode)> = fx_set();
        let mut has_http_owners = false;
        let mut push_symbol = |barrel: &FileNode, symbol: &NodeId| {
            barrel_symbols
                .entry(barrel.clone())
                .or_default()
                .push(symbol.clone());
        };

        let pure_barrel_files = graph.pure_barrel_files().cloned();
        let is_pure_barrel = |file: &FileNode| {
            pure_barrel_files
                .as_ref()
                .is_none_or(|pure| pure.contains(file))
        };

        for (from, to, kind) in graph.traversal_edges().iter_edges() {
            match kind {
                EdgeKind::SymbolReexport | EdgeKind::SymbolTypeReexport => {
                    if let (
                        NodeId::Symbol { file: barrel, .. },
                        NodeId::Symbol { file: target, .. },
                    ) = (from, to)
                    {
                        if !is_pure_barrel(barrel) {
                            if kind == EdgeKind::SymbolReexport {
                                mixed_reexports.insert((barrel.clone(), target.clone()));
                                push_symbol(barrel, from);
                            }
                            continue;
                        }
                        let key = (barrel.clone(), target.clone());
                        reexports.entry(key).or_default().push(from.clone());
                        target_reexporters
                            .entry(target.clone())
                            .or_default()
                            .push(from.clone());
                        push_symbol(barrel, from);
                    }
                }
                EdgeKind::SymbolImport | EdgeKind::SymbolTypeImport => {
                    if let (NodeId::File(importer), NodeId::Symbol { file: target, .. }) =
                        (from, to)
                    {
                        non_barrel_edges.insert((importer.clone(), target.clone()));
                    }
                }
                EdgeKind::HttpCall => {
                    // `Symbol --HttpCall--> route`: a client module narrowed to
                    // the exported function that makes the call.
                    if let NodeId::Symbol { file, .. } = from {
                        has_http_owners = true;
                        push_symbol(file, from);
                    }
                }
                EdgeKind::SymbolImportUnknown => {
                    if let (NodeId::File(importer), NodeId::File(target)) = (from, to) {
                        non_barrel_edges.insert((importer.clone(), target.clone()));
                        unknown_edges.insert((importer.clone(), target.clone()));
                    }
                }
                _ => {}
            }
        }
        drop(push_symbol);

        for pair in graph.unknown_symbol_targets() {
            non_barrel_edges.insert(pair.clone());
            unknown_edges.insert(pair.clone());
        }
        for pair in graph.side_effect_imports() {
            non_barrel_edges.insert(pair.clone());
        }
        for (intermediate, outer_symbol) in graph.star_intermediate_relays() {
            target_reexporters
                .entry(intermediate.clone())
                .or_default()
                .push(outer_symbol.clone());
            symbol_intermediate_barrels
                .entry(outer_symbol.clone())
                .or_default()
                .push(intermediate.clone());
        }

        for list in reexports
            .values_mut()
            .chain(target_reexporters.values_mut())
            .chain(barrel_symbols.values_mut())
        {
            list.sort();
            list.dedup();
        }
        for list in symbol_intermediate_barrels.values_mut() {
            list.sort();
            list.dedup();
        }

        Self {
            reexports,
            target_reexporters,
            barrel_symbols,
            symbol_intermediate_barrels,
            non_barrel_edges,
            unknown_edges,
            side_effect_imports: graph.side_effect_imports().clone(),
            star_relay_edges: graph.star_reexport_relays().clone(),
            mixed_reexports,
            pure_barrel_files,
            has_http_owners,
        }
    }

    pub fn is_empty(&self) -> bool {
        self.reexports.is_empty() && !self.has_http_owners
    }
    pub fn is_pure_reexport(&self, barrel: &FileNode, target: &FileNode) -> bool {
        if self
            .pure_barrel_files
            .as_ref()
            .is_some_and(|pure| !pure.contains(barrel))
        {
            return false;
        }
        let key = (barrel.clone(), target.clone());
        !self.non_barrel_edges.contains(&key)
            && (self.reexports.contains_key(&key) || self.star_relay_edges.contains(&key))
    }

    pub fn has_any_symbol_edge(&self, importer: &FileNode, target: &FileNode) -> bool {
        let key = (importer.clone(), target.clone());
        self.non_barrel_edges.contains(&key)
            || self.reexports.contains_key(&key)
            || self.star_relay_edges.contains(&key)
            || self.mixed_reexports.contains(&key)
    }

    pub fn has_unknown_import(&self, importer: &FileNode, target: &FileNode) -> bool {
        self.unknown_edges
            .contains(&(importer.clone(), target.clone()))
    }
    pub fn has_side_effect_import(&self, importer: &FileNode, target: &FileNode) -> bool {
        self.side_effect_imports
            .contains(&(importer.clone(), target.clone()))
    }

    pub fn triggers_fallback(&self, importer: &FileNode, target: &FileNode) -> bool {
        self.has_unknown_import(importer, target)
            || self.has_side_effect_import(importer, target)
            || !self.has_any_symbol_edge(importer, target)
    }

    pub fn intermediate_barrels_for(&self, symbol: &NodeId) -> &[FileNode] {
        self.symbol_intermediate_barrels
            .get(symbol)
            .map(Vec::as_slice)
            .unwrap_or_default()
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

#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
#[path = "barrel_index_tests.rs"]
mod tests;
