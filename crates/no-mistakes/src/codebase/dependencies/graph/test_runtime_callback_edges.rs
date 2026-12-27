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
                } => {
                    // A default can originate in the invoking module itself.
                    // Explicit arguments can instead name the outer import.
                    let importer =
                        runtime_importer(&graph.import_targets, &site.file, file, specifier);
                    self.call_entries
                        .get(importer)
                        .and_then(|imports| imports.get(specifier))
                        .map(|entry| (entry, specifier, export_path, importer))
                }
                _ => None,
            };
            let Some((entry, specifier, export, importer)) = redirect else {
                targets.extend(candidate.node.cloned());
                continue;
            };
            redirected = true;
            // A full mock cuts the entry from this root's load closure.
            if loaded.contains(entry.as_ref()) {
                let member = graph
                    .import_targets
                    .get(importer)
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
        pending: &mut Vec<RuntimeCallback>,
    ) {
        let Some(callbacks) = graph
            .import_targets
            .get(&outer.file)
            .and_then(|file| file.runtime_callbacks.get(&(outer.offset, target.clone())))
        else {
            return;
        };
        for call in &callbacks.calls {
            let Some(indices) = graph.call_sites_by_file.get(&call.file) else {
                continue;
            };
            let Some(index) = indices.clone().find(|&i| {
                let base = &graph.resolved_call_sites[i];
                base.offset == call.offset && base.source_callee == call.source_callee
            }) else {
                continue;
            };
            let contribution = |caller: NodeId, importer: &Path, site: &ResolvedCallSite| {
                let (redirected, nodes) = self.project_targets(graph, loaded, importer, site);
                if !redirected && nodes.is_empty() {
                    return RuntimeCallback {
                        caller,
                        index,
                        targets: vec![site.clone()],
                    };
                }
                RuntimeCallback {
                    caller,
                    index,
                    targets: nodes
                        .into_iter()
                        .map(|node| ResolvedCallSite {
                            target_node: Some(node),
                            ..site.clone()
                        })
                        .collect(),
                }
            };
            pending.push(contribution(site_source_node(outer), &outer.file, call));
            let original = &graph.resolved_call_sites[index];
            if !original.targets().is_empty() {
                // A caller in any module can independently supply the original callback.
                let owner = site_source_node(original);
                for (caller, kind) in graph.edges.reverse_neighbors(&owner).into_iter().flatten() {
                    if *kind == EdgeKind::Call && !callbacks.owners.contains(caller) {
                        pending.push(contribution(
                            caller.clone(),
                            caller.as_file().unwrap_or(&original.file),
                            original,
                        ));
                    }
                }
            }
        }
    }
}

struct RuntimeCallback {
    caller: NodeId,
    index: usize,
    targets: Vec<ResolvedCallSite>,
}

// Callers inside the projected body already have occurrence-specific inputs.
// Only an independent caller can keep a superseded canonical contribution.
struct RuntimeBodyCallbacks {
    owners: std::sync::Arc<FxHashSet<NodeId>>,
    calls: Vec<ResolvedCallSite>,
}
