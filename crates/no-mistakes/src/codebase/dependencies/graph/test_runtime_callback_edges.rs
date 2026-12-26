impl TestRuntimeEdges {
    // Callback arguments are imported by the caller, even when their invocation
    // occurs inside another package. Use the same load cut as a direct call.
    fn project_targets(
        &self,
        graph: &DepGraph,
        loaded: &FxHashSet<PathBuf>,
        file: &Path,
        site: &ResolvedCallSite,
    ) -> (bool, Vec<NodeId>) {
        let mut redirected = false;
        let mut targets = Vec::new();
        for candidate in site.targets() {
            let redirect = match candidate.target {
                KnownCallTargetRef::ModuleExport {
                    specifier,
                    export_path,
                    ..
                } => self
                    .call_entries
                    .get(file)
                    .and_then(|imports| imports.get(specifier))
                    .map(|entry| (entry, specifier, export_path)),
                _ => None,
            };
            let Some((entry, specifier, export)) = redirect else {
                targets.extend(candidate.node.cloned());
                continue;
            };
            redirected = true;
            // A full mock cuts the entry from this root's load closure.
            if loaded.contains(entry.as_ref()) {
                let member = graph
                    .import_targets
                    .get(file)
                    .and_then(|targets| targets.runtime_members.get(specifier))
                    .and_then(|members| members.get(export));
                if let Some(node) = member {
                    targets.push(node.clone());
                } else {
                    targets.extend(
                        graph
                            .resolve_exported_callable_root(entry, export)
                            .unwrap_or_default(),
                    );
                }
            }
        }
        (redirected, targets)
    }
    fn add_runtime_callbacks(
        &self,
        graph: &DepGraph,
        loaded: &FxHashSet<PathBuf>,
        outer: &ResolvedCallSite,
        target: &NodeId,
        retained: &mut FxHashSet<CanonicalEdge<NodeId, EdgeKind>>,
        sites: &mut FxHashMap<usize, Vec<ResolvedCallSite>>,
    ) {
        let Some(callbacks) = graph
            .import_targets
            .get(&outer.file)
            .and_then(|file| file.runtime_callbacks.get(&(outer.offset, target.clone())))
        else {
            return;
        };
        for call in callbacks {
            let Some(indices) = graph.call_sites_by_file.get(&call.file) else {
                continue;
            };
            let Some(index) = indices.clone().find(|&i| {
                let base = &graph.resolved_call_sites[i];
                base.offset == call.offset && base.source_callee == call.source_callee
            }) else {
                continue;
            };
            let (_, nodes) = self.project_targets(graph, loaded, &outer.file, call);
            for node in nodes {
                retained.insert(CanonicalEdge::new(
                    site_source_node(call),
                    node.clone(),
                    EdgeKind::Call,
                ));
                sites.entry(index).or_default().push(ResolvedCallSite {
                    target_node: Some(node),
                    ..call.clone()
                });
            }
        }
    }
}
