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
                    .and_then(FileImportTargets::extras)
                    .and_then(|extras| extras.runtime_members.get(specifier))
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
            .and_then(FileImportTargets::extras)
            .and_then(|extras| extras.runtime_callbacks.get(&(outer.offset, target.clone())))
        else {
            return;
        };
        for (source, call) in &callbacks.calls {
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
                            target_node: Some(Box::new(node)),
                            ..site.clone()
                        })
                        .collect(),
                }
            };
            let importer =
                callback_importer(&graph.import_targets, call, &outer.file, source.as_file());
            pending.push(contribution(source.clone(), importer, call));
            for (caller, input) in callbacks.independent.iter() {
                if input.file == call.file
                    && input.offset == call.offset
                    && input.source_callee == call.source_callee
                {
                    pending.push(contribution(
                        caller.clone(),
                        caller.as_file().unwrap_or(&input.file),
                        input,
                    ));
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
    independent: std::sync::Arc<Vec<(NodeId, ResolvedCallSite)>>,
    calls: Vec<(NodeId, ResolvedCallSite)>,
}

// A wrapper can either import a callback itself or receive it from its caller.
// Keep its own import when present, even if the wrapper has an upstream caller.
fn callback_importer<'a>(
    imports: &ImportTargetMap,
    call: &ResolvedCallSite,
    outer: &'a Path,
    upstream: Option<&'a Path>,
) -> &'a Path {
    let Some(upstream) = upstream else {
        return outer;
    };
    if let Some(file) = imports.get(outer) {
        for candidate in call.targets() {
            if let KnownCallTargetRef::ModuleExport { specifier, .. } = candidate.target {
                if file.records.contains_key(specifier) {
                    return outer;
                }
            }
        }
    }
    upstream
}
