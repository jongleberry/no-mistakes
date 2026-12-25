/// Narrow export-level selector projection restricted to pure re-export barrel
/// modules and their direct importers. Non-pure modules emit no symbol nodes or
/// edges and keep their whole-module import edges.
fn selector_sites_with_pure_barrels(
    input: &GraphEdgeBuildInputs<'_>,
    facts: &dyn TsFactLookup,
) -> SelectorImportSites {
    SelectorImportSites {
        pure_barrel_files: Some(
            input
                .graph_files
                .indexable()
                .iter()
                .filter(|path| {
                    facts
                        .get_ts_facts(path)
                        .is_some_and(|file| file.is_pure_reexport_module)
                })
                .map(|path| FileNode::new(input.interner.intern_path(path)))
                .collect(),
        ),
        ..SelectorImportSites::default()
    }
}

fn merge_barrel_reexport_selectors(
    edge_inputs: &GraphEdgeBuildInputs<'_>,
    facts: Option<&dyn TsFactLookup>,
    resolver: &dyn ImportResolution,
    workspace: &crate::codebase::workspace_resolution::IndexedWorkspaceMap,
    import_targets: &ImportTargetMap,
    (forward, reverse): (&mut EdgeMap, &mut EdgeMap),
    selector_import_sites: &mut SelectorImportSites,
) {
    if !edge_inputs.plan.barrel_reexport_selectors || edge_inputs.plan.symbol_import_selectors {
        return;
    }
    let facts = facts.expect("barrel selector plan requires TS facts");
    let (edges, sites) =
        collect_barrel_reexport_selectors(edge_inputs, facts, resolver, workspace, reverse);
    selector_import_sites.extend(sites);
    merge_edges(forward, reverse, edges);
    if edge_inputs.plan.vitest_barrel_runtime {
        merge_vitest_barrel_runtime(
            edge_inputs,
            facts,
            import_targets,
            (forward, reverse),
            selector_import_sites,
        );
    } else {
        selector_import_sites.inert_modules = Some(inert_modules(edge_inputs, facts));
        // No pure barrel leaves this None, and the index reads None as every
        // file being pure. An empty set means none of them are. Vitest still
        // stops on None, so this stays on the Playwright branch.
        if selector_import_sites.pure_barrel_files.is_none() {
            selector_import_sites.pure_barrel_files = Some(fx_set());
        }
    }
}

fn inert_modules(
    input: &GraphEdgeBuildInputs<'_>,
    facts: &dyn TsFactLookup,
) -> FxHashSet<FileNode> {
    let files = input.graph_files.indexable().iter();
    files
        .filter(|path| {
            facts
                .get_ts_facts(path)
                .is_some_and(|file| file.inert_module_body)
        })
        .map(|path| FileNode::new(input.interner.intern_path(path)))
        .collect()
}

fn collect_barrel_reexport_selectors(
    input: &GraphEdgeBuildInputs<'_>,
    facts: &dyn TsFactLookup,
    resolver: &dyn ImportResolution,
    workspace: &crate::codebase::workspace_resolution::IndexedWorkspaceMap,
    reverse: &EdgeMap,
) -> (Vec<Edge>, SelectorImportSites) {
    let pure_barrels: Vec<&PathBuf> = input
        .graph_files
        .indexable()
        .par_iter()
        .filter(|path| {
            facts
                .get_ts_facts(path)
                .is_some_and(|file| file.is_pure_reexport_module && file.symbols.is_some())
        })
        .collect();
    if pure_barrels.is_empty() {
        return (Vec::new(), SelectorImportSites::default());
    }
    let pure_barrel_set: FxHashSet<&Path> =
        pure_barrels.iter().map(|path| path.as_path()).collect();
    let mut sites = SelectorImportSites {
        pure_barrel_files: Some(
            pure_barrels
                .iter()
                .map(|path| FileNode::new(input.interner.intern_path(path)))
                .collect(),
        ),
        ..SelectorImportSites::default()
    };
    let barrel_results: Vec<_> = pure_barrels
        .par_iter()
        .filter_map(|path| {
            let symbols = facts.get_ts_facts(path)?.symbols.as_ref()?;
            let inputs = ExportEdgeInputs {
                path,
                symbols,
                facts,
                resolver,
                workspace,
                visible_files: input.graph_files,
                graph_files: input.graph_files,
                interner: &input.interner,
            };
            Some(collect_pure_barrel_reexports(inputs))
        })
        .collect();
    let mut edges = Vec::new();
    let mut barrel_exports: FxHashSet<NodeId> = fx_set();
    for (barrel_edges, barrel_sites) in barrel_results {
        for edge in &barrel_edges {
            if matches!(
                edge.2,
                EdgeKind::SymbolReexport | EdgeKind::SymbolTypeReexport
            ) {
                barrel_exports.insert(edge.0.clone());
            }
        }
        edges.extend(barrel_edges);
        sites.extend(barrel_sites);
    }
    let mut importer_paths: FxHashSet<&Path> = fx_set();
    for barrel in &pure_barrels {
        let node = NodeId::file_in(&input.interner, barrel);
        for (neighbor, _) in reverse.get(&node).into_iter().flatten() {
            if let NodeId::File(importer) = neighbor {
                if !pure_barrel_set.contains(importer.as_ref()) {
                    importer_paths.insert(importer.as_ref());
                }
            }
        }
    }
    let importers: Vec<&Path> = importer_paths.into_iter().collect();
    let consumer_results: Vec<_> = importers
        .par_iter()
        .filter_map(|path| {
            let file_facts = facts.get_ts_facts(path)?;
            let symbols = file_facts.symbols.as_ref()?;
            let inputs = ExportEdgeInputs {
                path,
                symbols,
                facts,
                resolver,
                workspace,
                visible_files: input.graph_files,
                graph_files: input.graph_files,
                interner: &input.interner,
            };
            Some(collect_pure_barrel_consumer(
                inputs,
                file_facts,
                &pure_barrel_set,
                &barrel_exports,
                NamedReexport::KeepFile,
                false,
            ))
        })
        .collect();
    for (consumer_edges, consumer_sites) in consumer_results {
        edges.extend(consumer_edges);
        sites.extend(consumer_sites);
    }
    (edges, sites)
}
