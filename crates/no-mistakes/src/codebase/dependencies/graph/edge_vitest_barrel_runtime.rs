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
    sites.initializing_barrel_imports = initializing_barrel_imports(facts, reverse, barrels);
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

fn initializing_barrel_imports(
    facts: &dyn TsFactLookup,
    reverse: &EdgeMap,
    barrels: &FxHashSet<FileNode>,
) -> FxHashSet<(FileNode, FileNode)> {
    let mut seen: FxHashSet<FileNode> = reverse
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
    let mut pending: Vec<_> = seen.iter().cloned().collect();
    let mut imports = fx_set();
    // Follow eager imports of modules whose execution can be observed. Keep
    // their file-level paths through barrels while leaving symbol paths intact.
    while let Some(loaded) = pending.pop() {
        let dependency = NodeId::File(loaded.clone());
        for (importer, kind) in reverse.get(&dependency).into_iter().flatten() {
            if !barrel_import_edge::is_runtime_barrel_import(*kind) {
                continue;
            }
            let NodeId::File(file) = importer else {
                continue;
            };
            if barrels.contains(file) {
                imports.insert((file.clone(), loaded.clone()));
            }
            if seen.insert(file.clone()) {
                pending.push(file.clone());
            }
        }
    }
    imports
}
