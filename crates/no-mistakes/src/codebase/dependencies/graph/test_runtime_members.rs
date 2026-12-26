// Resolve only requested members while the canonical class indexes are alive.
// The runner decides later whether this entry is actually loaded.
fn index_runtime_members(
    imports: &mut ImportTargetMap,
    sites: &[ResolvedCallSite],
    exports: &FxHashMap<(PathBuf, String), ExportedCallableResolution>,
    indexes: &CallableResolutionIndexes,
    facts: &dyn TsFactLookup,
    inputs: &GraphEdgeBuildInputs<'_>,
    resolver: &dyn ImportResolution,
) {
    let mut requests = Vec::new();
    for site in sites {
        for candidate in site.targets() {
            let KnownCallTargetRef::ModuleExport {
                specifier,
                export_path,
                ..
            } = candidate.target
            else {
                continue;
            };

            let Some(file) = imports.get_mut(&site.file) else {
                continue;
            };
            let Some(entry) = file.records.get(specifier).and_then(|spec| {
                spec.by_kind
                    .values()
                    .find(|record| record.graph_edges & import_edge_bit(EdgeKind::Import) != 0)
                    .and_then(|record| record.workspace_entry.as_ref())
            }) else {
                continue;
            };
            let parts = export_path.split_once('.');
            let name = parts.map_or(export_path, |(class, _)| class);
            let Some(ExportedCallableResolution::Callable(path, scope, Some(id))) =
                exports.get(&(entry.to_path_buf(), name.to_owned()))
            else {
                continue;
            };
            let target = if let Some((_, member)) = parts {
                let Some((scope, method)) = indexes
                    .file(facts, path)
                    .and_then(|index| index.imported_static_member(*id, member))
                else {
                    continue;
                };
                let node = NodeId::callable(path, scope, method);
                file.runtime_members
                    .entry(specifier.to_owned())
                    .or_default()
                    .insert(export_path.to_owned(), node.clone());
                node
            } else {
                NodeId::callable(path, scope.clone(), *id)
            };
            requests.push((site, target));
        }
    }
    if requests.is_empty() {
        return;
    }
    // Index occurrences, keeping the canonical sites as the only source of edges.
    let mut bodies = fx_map();
    for site in sites {
        bodies
            .entry(site_source_node(site))
            .or_insert_with(Vec::new)
            .push(site);
    }
    for (site, target) in requests {
        // Resolved helper calls supply parameter inputs even though only
        // unresolved sites need new edges. Visit recursive helpers once.
        let mut seen = fx_set();
        let mut pending = vec![&target];
        let mut body = Vec::new();
        while let Some(node) = pending.pop() {
            if !seen.insert(node) {
                continue;
            }
            if let Some(calls) = bodies.get(node) {
                for &call in calls {
                    pending.extend(call.target_nodes());
                    body.push(call);
                }
            }
        }
        if body.iter().all(|call| call.target_node.is_some()) {
            continue;
        }
        let mut projection = CallPass::default();
        projection.sites.push(ResolvedCallSite {
            target_node: Some(target.clone()),
            target: ResolvedCallTarget::Unknown,
            ..site.clone()
        });
        projection.sites.extend(body.iter().copied().cloned());
        refine_value_calls(inputs, facts, resolver, indexes, &mut projection);
        let callbacks = projection
            .sites
            .into_iter()
            .skip(1)
            .zip(body)
            .filter(|(call, original)| {
                original.target_node.is_none() && call.target_nodes().next().is_some()
            })
            .map(|(call, _)| call)
            .collect::<Vec<_>>();
        if !callbacks.is_empty() {
            imports
                .entry(site.file.clone())
                .or_default()
                .runtime_callbacks
                .insert((site.offset, target), callbacks);
        }
    }
}

impl CallableFileIndex {
    fn imported_static_member(&self, id: CallableId, member: &str) -> Option<(String, CallableId)> {
        let class = self
            .class_bindings
            .values()
            .flat_map(|bindings| bindings.values())
            .find(|class| class.class_id == id)?;
        let (owner, method) = self.resolve_static_member(class, member, InvocationKind::Call)?;
        Some((format!("{}/{member}", owner.scope), method))
    }
}
