#[derive(Default)]
struct VitestInitialization {
    effectful_files: FxHashSet<FileNode>,
    eager_imports: FxHashSet<(FileNode, FileNode)>,
}

fn merge_vitest_barrel_runtime(
    inputs: &GraphEdgeBuildInputs<'_>,
    facts: &dyn TsFactLookup,
    import_targets: &ImportTargetMap,
    (forward, reverse): (&mut EdgeMap, &mut EdgeMap),
    sites: &mut SelectorImportSites,
) {
    let Some(barrels) = &sites.pure_barrel_files else {
        return;
    };
    sites.vitest_initialization.effectful_files = reverse
        .keys()
        .filter_map(|node| {
            let NodeId::File(file) = node else {
                return None;
            };
            (!facts
                .get_ts_facts(file.as_ref())
                .is_some_and(|facts| facts.inert_module_body))
            .then(|| file.clone())
        })
        .collect();
    sites.vitest_initialization.eager_imports = eager_vitest_imports(inputs, facts, import_targets);
    let edges = import_targets
        .par_iter()
        .flat_map_iter(|(importer, targets)| {
            facts
                .get_ts_facts(importer)
                .into_iter()
                .flat_map(vitest_import_calls)
                .filter_map(move |call| {
                    if call.computed || call.receiver != VitestReceiver::Direct {
                        return None;
                    }
                    let ImportTarget::File(target) = targets.get(call.specifier)? else {
                        return None;
                    };
                    let barrel = FileNode::new(inputs.interner.intern_path(target));
                    barrels.contains(&barrel).then(|| {
                        (
                            NodeId::file_in(&inputs.interner, importer),
                            NodeId::File(barrel),
                            EdgeKind::DynamicImport,
                        )
                    })
                })
        })
        .collect();
    merge_edges(forward, reverse, edges);
}

/// Local and workspace loads share the same evaluation rules. Use the
/// prepared targets so aliases and package exports need no second resolution.
fn eager_vitest_imports(
    inputs: &GraphEdgeBuildInputs<'_>,
    facts: &dyn TsFactLookup,
    import_targets: &ImportTargetMap,
) -> FxHashSet<(FileNode, FileNode)> {
    import_targets
        .par_iter()
        .filter_map(|(path, targets)| Some((path, targets, facts.get_ts_facts(path)?)))
        .flat_map_iter(|(path, targets, file)| {
            let evaluation = std::cell::OnceCell::new();
            file.imports
                .iter()
                .enumerate()
                .filter_map(move |(index, import)| {
                    if import.computed
                        || matches!(import.kind, ImportKind::Type | ImportKind::RequireResolve)
                    {
                        return None;
                    }
                    let record = targets.records.get(&import.specifier)?;
                    let ImportTarget::File(target) = &record.target else {
                        return None;
                    };
                    // Static code imports already have unconditional Import edges.
                    // AssetImport also represents deferred loads, so retain their timing.
                    if import.kind == ImportKind::Static
                        && import.specifier.starts_with('.')
                        && is_indexable(target)
                    {
                        return None;
                    }
                    let eager = match import.function_scope_id {
                        Some(id) => evaluation
                            .get_or_init(|| import_scopes(file, ImportRoots::Evaluation))
                            .contains(&id),
                        None => file.instance_field_imports.binary_search(&index).is_err(),
                    };
                    eager.then(|| {
                        let from = FileNode::new(inputs.interner.intern_path(path));
                        let preferred = FileNode::new(inputs.interner.intern_path(target));
                        std::iter::once(preferred)
                            .chain(record.workspace_entry.clone())
                            .map(move |to| (from.clone(), to))
                    })
                })
                .flatten()
        })
        .collect()
}

impl DepGraph {
    /// A removed initializer can affect consumers that still load the module.
    pub(crate) fn retain_previous_initialization(&mut self, path: &Path) {
        self.selector_import_sites
            .vitest_initialization
            .effectful_files
            .insert(FileNode::new(path.into()));
    }
}

impl DepGraph {
    /// Under Vitest's standard loader, JSON provides a value but cannot
    /// initialize the importer. Keep the eager edge so registration still runs.
    pub(crate) fn classify_json_data(&mut self, changed: &[PathBuf], sources: &SourceStore) {
        for path in changed
            .iter()
            .filter(|path| path.extension().is_some_and(|ext| ext == "json"))
        {
            let file = FileNode::new(path.as_path().into());
            let initialization = &mut self.selector_import_sites.vitest_initialization;
            if initialization.effectful_files.contains(&file)
                && sources.parse_json_path(path).is_ok()
            {
                initialization.effectful_files.remove(&file);
            }
        }
    }
}
