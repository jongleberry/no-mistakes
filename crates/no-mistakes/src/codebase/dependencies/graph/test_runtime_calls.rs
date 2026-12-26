pub(crate) fn site_source_node(site: &ResolvedCallSite) -> NodeId {
    site.caller.as_deref().map_or_else(
        || NodeId::file(&site.file),
        |symbol| {
            site.caller_id.map_or_else(
                || NodeId::symbol(&site.file, symbol),
                |id| NodeId::callable(&site.file, symbol.to_string(), id),
            )
        },
    )
}

/// Per-occurrence targets for argument provenance and a sparse projection of
/// the same typed edges for forward and reverse traversal.
#[derive(Default)]
pub(crate) struct TestRuntimeCalls {
    sites: FxHashMap<usize, Vec<NodeId>>,
    overlay: crate::edge_index::SetupEdgeOverlay<NodeId, EdgeKind>,
}

impl TestRuntimeEdges {
    pub(crate) fn calls(
        &self,
        graph: &DepGraph,
        facts: &dyn TsFactLookup,
        loaded: &FxHashSet<PathBuf>,
    ) -> TestRuntimeCalls {
        let mut sites = fx_map();
        let mut removed = fx_set();
        let mut retained = fx_set();
        for (file, imports) in &self.call_entries {
            let Some(indices) = graph.call_sites_by_file.get(file) else {
                continue;
            };
            for index in indices.clone() {
                let site = &graph.resolved_call_sites[index];
                let mut redirected = false;
                let mut targets = Vec::new();
                for candidate in site.targets() {
                    let redirect = match candidate.target {
                        KnownCallTargetRef::ModuleExport {
                            specifier,
                            export_path,
                            ..
                        } => imports.get(specifier).map(|entry| (entry, export_path)),
                        _ => None,
                    };
                    let Some((entry, export)) = redirect else {
                        targets.extend(candidate.node.cloned());
                        continue;
                    };
                    redirected = true;
                    // A full mock cuts the entry from this root's load closure.
                    if loaded.contains(entry.as_ref()) {
                        targets.extend(graph.runtime_callable(entry, export, facts));
                    }
                }
                let caller = site_source_node(site);
                let edge = |target: &NodeId| {
                    CanonicalEdge::new(caller.clone(), target.clone(), EdgeKind::Call)
                };
                if redirected {
                    removed.extend(site.target_nodes().map(edge));
                    targets.sort();
                    targets.dedup();
                    retained.extend(targets.iter().map(edge));
                    sites.insert(index, targets);
                } else {
                    retained.extend(site.target_nodes().map(edge));
                }
            }
        }
        // A second occurrence can still contribute the same canonical edge.
        removed.retain(|edge| !retained.contains(edge));
        let mut overlay = crate::edge_index::SetupEdgeOverlay::from_setup_edges(
            &graph.edges,
            retained.into_iter().collect(),
            |(node, kind)| adjacency_sort_key(node, *kind),
        );
        overlay.remove_base_edges(&graph.edges, removed);
        TestRuntimeCalls { sites, overlay }
    }
}

impl DepGraph {
    fn runtime_callable(
        &self,
        entry: &Path,
        export: &str,
        facts: &dyn TsFactLookup,
    ) -> Option<NodeId> {
        if let Some(nodes) = self.resolve_exported_callable_root(entry, export) {
            return nodes.into_iter().next();
        }
        // Class members are indexed by class identity, not as module exports.
        let (class, member) = export.split_once('.')?;
        let ExportedCallableResolution::Callable(file, scope, Some(id)) = self
            .callable_export_resolutions
            .get(&(entry.to_owned(), class.to_owned()))?
        else {
            return None;
        };
        let (_, _, method) = facts
            .get_ts_facts(file)?
            .class_member_callable_ids
            .iter()
            .find(|(owner, name, _)| owner == id && name == member)?;
        self.unique_callable_node(file, &format!("{scope}/{member}"), Some(*method))
    }
}

impl TestRuntimeCalls {
    pub(crate) fn targets<'a>(
        &'a self,
        index: usize,
        site: &'a ResolvedCallSite,
    ) -> impl Iterator<Item = &'a NodeId> {
        let replacement = self.sites.get(&index);
        replacement
            .into_iter()
            .flatten()
            .chain(site.target_nodes().filter(move |_| replacement.is_none()))
    }

    pub(crate) fn sources(&self, graph: &DepGraph, roots: &[NodeId]) -> FxHashSet<NodeId> {
        graph.call_source_nodes_with_edges(
            roots,
            CallTraversal::Transitive,
            None,
            crate::edge_index::TraversalEdges::new(&graph.edges, Some(&self.overlay)),
        )
    }
}
