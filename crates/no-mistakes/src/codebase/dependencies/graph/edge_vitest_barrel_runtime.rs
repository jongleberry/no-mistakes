#[derive(Default)]
struct VitestInitialization {
    effectful_files: FxHashSet<FileNode>,
    eager_workspace_imports: FxHashSet<(FileNode, FileNode)>,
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

impl DepGraph {
    /// A removed initializer can affect consumers that still load the module.
    pub(crate) fn retain_previous_initialization(&mut self, path: &Path) {
        self.selector_import_sites
            .vitest_initialization
            .effectful_files
            .insert(FileNode::new(path.into()));
    }
}
