#[derive(Default)]
struct VitestInitialization {
    possible_loaders: Vec<NodeId>,
    broad_readers: OnceLock<FxHashSet<NodeId>>,
    effectful_files: FxHashSet<FileNode>,
    eager_imports: FxHashSet<(FileNode, FileNode)>,
}

fn merge_vitest_barrel_runtime(
    inputs: &GraphEdgeBuildInputs<'_>,
    facts: &dyn TsFactLookup,
    import_targets: &ImportTargetMap,
    forward: &mut EdgeMap,
    sites: &mut SelectorImportSites,
) {
    let Some(barrels) = &sites.pure_barrel_files else {
        return;
    };
    sites.vitest_initialization.possible_loaders = possible_vitest_loaders(inputs, facts);
    sites.vitest_initialization.effectful_files = forward
        .values()
        .flatten()
        .filter_map(|(node, _)| {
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
    let loads: Vec<_> = import_targets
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
                    let ImportTarget::File(target) =
                        targets.get_for_kind(call.specifier, ImportKind::Dynamic)?
                    else {
                        return None;
                    };
                    let barrel = FileNode::new(inputs.interner.intern_path(target));
                    barrels
                        .contains(&barrel)
                        .then(|| (FileNode::new(inputs.interner.intern_path(importer)), barrel))
                })
        })
        .collect();
    // importActual and importMock share the file edge with import().
    let edges = loads
        .into_iter()
        .map(|pair| {
            sites.named_dynamic_imports.remove(&pair);
            (
                NodeId::File(pair.0),
                NodeId::File(pair.1),
                EdgeKind::DynamicImport,
            )
        })
        .collect();
    merge_edges(forward, edges);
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
                    let record = targets.record_for_kind(&import.specifier, import.kind)?;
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
    #[doc(hidden)]
    pub fn retain_previous_initialization(&mut self, path: &Path) {
        let file = FileNode::new(path.into());
        if let Some(inert) = &mut self.selector_import_sites.inert_modules {
            inert.remove(&file);
            return;
        }
        self.selector_import_sites
            .vitest_initialization
            .effectful_files
            .insert(file);
    }
}
