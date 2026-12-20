#[derive(Default)]
struct ExportedSymbols {
    runtime: FxHashMap<FileNode, FxHashSet<NodeId>>,
    type_only: FxHashSet<NodeId>,
}

impl ExportedSymbols {
    fn from_edges<'a>(edges: impl Iterator<Item = &'a Edge>) -> Self {
        let mut exported = Self::default();
        for (from, to, kind) in edges {
            if !matches!(from, NodeId::File(_)) {
                continue;
            }
            match star_edge_namespace(kind).unwrap_or(StarExportNamespace::Type) {
                StarExportNamespace::Value => {
                    if let NodeId::Symbol { file, .. } = to {
                        exported
                            .runtime
                            .entry(file.clone())
                            .or_default()
                            .insert(to.clone());
                    }
                }
                StarExportNamespace::Type => {
                    exported.type_only.insert(to.clone());
                }
            }
        }
        exported
    }

    fn contains(&self, symbol: &NodeId, type_only: bool) -> bool {
        matches!(symbol, NodeId::Symbol { file, .. }
            if self.runtime.get(file).is_some_and(|exports| exports.contains(symbol)))
            || (type_only && self.type_only.contains(symbol))
    }
}
