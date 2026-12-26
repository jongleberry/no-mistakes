// Resolve only requested members while the canonical class indexes are alive.
// The runner decides later whether this entry is actually loaded.
fn index_runtime_members(
    imports: &mut ImportTargetMap,
    sites: &[ResolvedCallSite],
    exports: &FxHashMap<(PathBuf, String), ExportedCallableResolution>,
    indexes: &CallableResolutionIndexes,
    facts: &dyn TsFactLookup,
) {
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
            let Some((class, member)) = export_path.split_once('.') else {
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
            let Some(ExportedCallableResolution::Callable(path, _, Some(id))) =
                exports.get(&(entry.to_path_buf(), class.to_owned()))
            else {
                continue;
            };
            let Some(index) = indexes.file(facts, path) else {
                continue;
            };
            let Some((scope, method)) = index.imported_static_member(*id, member) else {
                continue;
            };
            file.runtime_members
                .entry(specifier.to_owned())
                .or_default()
                .insert(
                    export_path.to_owned(),
                    NodeId::callable(path, scope, method),
                );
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
