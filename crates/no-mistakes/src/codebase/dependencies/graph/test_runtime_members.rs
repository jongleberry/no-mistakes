// Resolve only requested members while the canonical class indexes are alive.
// The runner decides later whether this entry is actually loaded.
fn index_runtime_members(
    imports: &mut ImportTargetMap,
    pass: &CallPass,
    exports: &CallableExportResolutions,
    indexes: &CallableResolutionIndexes,
    facts: &dyn TsFactLookup,
    inputs: &GraphEdgeBuildInputs<'_>,
    resolver: &dyn ImportResolution,
) {
    let mut catalog = RuntimeCatalog {
        imports,
        exports,
        indexes,
        facts,
    };
    let mut requests = Vec::new();
    for site in &pass.sites {
        for target in catalog.targets(site, &site.file) {
            requests.push((site, target));
        }
    }
    if !requests.is_empty() {
        value_flow::runtime_callbacks(
            inputs,
            facts,
            resolver,
            indexes,
            pass,
            requests,
            &mut catalog,
        );
    }
}

struct RuntimeCatalog<'a> {
    imports: &'a mut ImportTargetMap,
    exports: &'a CallableExportResolutions,
    indexes: &'a CallableResolutionIndexes,
    facts: &'a dyn TsFactLookup,
}

impl RuntimeCatalog<'_> {
    fn targets(&mut self, site: &ResolvedCallSite, outer: &Path) -> Vec<NodeId> {
        let mut targets = Vec::new();
        for candidate in site.targets() {
            let KnownCallTargetRef::ModuleExport {
                specifier,
                export_path,
                ..
            } = candidate.target
            else {
                continue;
            };

            let importer = runtime_importer(self.imports, &site.file, outer, specifier);
            let Some(file) = self.imports.get_mut(importer) else {
                continue;
            };
            let Some(entry) = file.records.get(specifier).and_then(|spec| {
                spec.values_by_kind()
                    .find(|record| record.graph_edges & import_edge_bit(EdgeKind::Import) != 0)
                    .and_then(|record| record.workspace_entry.as_ref())
            }) else {
                continue;
            };
            let lookup = |name: &str| {
                self.exports
                    .get(entry.as_ref())
                    .and_then(|exports| exports.get(name))
            };
            let target = if let Some(ExportedCallableResolution::Callable(path, scope, Some(id))) =
                lookup(export_path)
            {
                NodeId::callable(path, scope.clone(), *id)
            } else {
                let Some((class, member)) = export_path.rsplit_once('.') else {
                    continue;
                };
                let Some(ExportedCallableResolution::Callable(path, _, Some(id))) = lookup(class)
                else {
                    continue;
                };
                let Some((scope, method)) = self
                    .indexes
                    .file(self.facts, path)
                    .and_then(|index| index.imported_static_member(*id, member))
                else {
                    continue;
                };
                let node = NodeId::callable(path, scope, method);
                file.extras_mut()
                    .runtime_members
                    .entry(specifier.to_owned())
                    .or_default()
                    .insert(export_path.to_owned(), node.clone());
                node
            };
            targets.push(target);
        }
        targets
    }
}

fn runtime_importer<'a>(
    imports: &ImportTargetMap,
    site: &'a Path,
    outer: &'a Path,
    specifier: &str,
) -> &'a Path {
    if imports
        .get(site)
        .is_some_and(|file| file.records.contains_key(specifier))
    {
        site
    } else {
        outer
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
