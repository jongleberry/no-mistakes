// Resolve only requested members while the canonical class indexes are alive.
// The runner decides later whether this entry is actually loaded.
fn index_runtime_members(
    imports: &mut ImportTargetMap,
    pass: &CallPass,
    exports: &FxHashMap<(PathBuf, String), ExportedCallableResolution>,
    indexes: &CallableResolutionIndexes,
    facts: &dyn TsFactLookup,
    inputs: &GraphEdgeBuildInputs<'_>,
    resolver: &dyn ImportResolution,
) {
    let mut requests = Vec::new();
    for site in &pass.sites {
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
    value_flow::runtime_callbacks(
        inputs,
        facts,
        resolver,
        indexes,
        pass,
        requests,
        |site, target, callbacks| {
            imports
                .entry(site.file.clone())
                .or_default()
                .runtime_callbacks
                .insert((site.offset, target), callbacks);
        },
    );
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
