impl DepGraph {
    fn collect_suppressed_mapped_edges(
        &self,
        owners: &[Vec<PathBuf>],
        walks: &[ProjectMapperWalk],
        edges: &mut Vec<CanonicalEdge<NodeId, EdgeKind>>,
    ) -> SuppressedImportEdges {
        let mut all_seen = crate::fx::PathSet::default();
        let mut candidates = crate::fx::FxHashSet::default();
        for walk in walks {
            all_seen.extend(walk.seen.iter().cloned());
            candidates.extend(walk.replaced.iter().cloned());
        }
        let owner_sets: Vec<crate::fx::PathSet> =
            owners.iter().map(|t| t.iter().cloned().collect()).collect();
        let mut suppressed = crate::fx::FxHashSet::default();
        for pair in candidates {
            let (source, ordinary_target) = &pair;
            if self.has_unowned_reverse_ancestor(source, &all_seen) {
                continue;
            }
            let reaching: Vec<usize> = walks
                .iter()
                .enumerate()
                .filter_map(|(idx, walk)| walk.seen.contains(source).then_some(idx))
                .collect();
            let kept_by_owned_test = reaching.iter().any(|&idx| {
                owner_sets[idx].contains(source) && !walks[idx].replaced.contains(&pair)
            });
            if kept_by_owned_test {
                continue;
            }
            for &idx in &reaching {
                if !walks[idx].replaced.contains(&pair) {
                    emit_ordinary_edges_for_reaching_tests(
                        source,
                        ordinary_target,
                        &walks[idx].parents,
                        &owner_sets[idx],
                        edges,
                    );
                }
            }
            suppressed.insert(pair);
        }
        suppressed
    }

    fn has_unowned_reverse_ancestor(&self, start: &Path, all_seen: &crate::fx::PathSet) -> bool {
        let mut visited = crate::fx::PathSet::default();
        let mut pending = vec![start.to_path_buf()];
        while let Some(current) = pending.pop() {
            if !visited.insert(current.clone()) {
                continue;
            }
            let Some(adj) = self.edges.reverse().get(&NodeId::file(&current)) else {
                continue;
            };
            for (node, _) in &adj.neighbors {
                let Some(importer) = node.as_file().filter(|path| *path != current.as_path())
                else {
                    continue;
                };
                if !all_seen.contains(importer) {
                    return true;
                }
                pending.push(importer.to_path_buf());
            }
        }
        false
    }
}

fn emit_ordinary_edges_for_reaching_tests(
    source: &Path,
    ordinary_target: &Path,
    parents: &FxHashMap<PathBuf, Vec<PathBuf>>,
    owner_tests: &crate::fx::PathSet,
    edges: &mut Vec<CanonicalEdge<NodeId, EdgeKind>>,
) {
    let mut visited = crate::fx::PathSet::default();
    let mut pending = vec![source.to_path_buf()];
    while let Some(current) = pending.pop() {
        if !visited.insert(current.clone()) {
            continue;
        }
        if owner_tests.contains(&current) {
            edges.push(CanonicalEdge::new(
                NodeId::file(&current),
                NodeId::file(ordinary_target),
                EdgeKind::Import,
            ));
        }
        if let Some(importers) = parents.get(&current) {
            pending.extend(importers.iter().cloned());
        }
    }
}

fn is_suppressed_mapped_edge(
    edge: &CanonicalEdge<NodeId, EdgeKind>,
    suppressed: &SuppressedImportEdges,
) -> bool {
    if suppressed.is_empty()
        || !matches!(
            edge.kind,
            EdgeKind::Import
                | EdgeKind::TypeImport
                | EdgeKind::DynamicImport
                | EdgeKind::Require
                | EdgeKind::WorkspaceImport
                | EdgeKind::AssetImport
        )
    {
        return false;
    }
    let (Some(from), Some(to)) = (edge.from.as_file(), edge.to.as_file()) else {
        return false;
    };
    from != to && suppressed.contains(&(from.to_path_buf(), to.to_path_buf()))
}
