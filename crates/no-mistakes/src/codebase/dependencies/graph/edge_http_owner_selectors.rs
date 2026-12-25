/// Export-level importer edges for client modules whose `HttpCall` edges leave
/// from an exported function (`Symbol --HttpCall--> route`). Those modules, a
/// module that only re-exports an http-linked export, and their direct
/// importers gain symbol nodes; every other module keeps its whole-module
/// edges. Importers that cannot be narrowed (namespace, dynamic,
/// side-effect, unknown names) land in the selector sites and keep the
/// whole-module fallback.
fn merge_http_owner_selectors(
    edge_inputs: &GraphEdgeBuildInputs<'_>,
    facts: Option<&dyn TsFactLookup>,
    resolver: &dyn ImportResolution,
    workspace: &crate::codebase::workspace_resolution::IndexedWorkspaceMap,
    maps: (&mut EdgeMap, &mut EdgeMap),
    selector_import_sites: &mut SelectorImportSites,
) {
    let (forward, reverse) = maps;
    if !edge_inputs.plan.barrel_reexport_selectors || edge_inputs.plan.symbol_import_selectors {
        return;
    }
    let Some(facts) = facts else { return };
    let (edges, sites) = {
        let linked: FxHashSet<&Path> = forward
            .iter()
            .filter(|(_, targets)| targets.iter().any(|(_, kind)| *kind == EdgeKind::HttpCall))
            .filter_map(|(from, _)| match from {
                NodeId::Symbol { file, .. } => Some(file.as_ref()),
                _ => None,
            })
            .collect();
        if linked.is_empty() {
            return;
        }
        let pure = selector_import_sites.pure_barrel_files.as_ref();
        collect_http_owner_consumers(
            edge_inputs,
            facts,
            resolver,
            workspace,
            reverse,
            (&linked, pure),
        )
    };
    selector_import_sites.extend(sites);
    merge_edges(forward, reverse, edges);
}

fn collect_http_owner_consumers(
    edge_inputs: &GraphEdgeBuildInputs<'_>,
    facts: &dyn TsFactLookup,
    resolver: &dyn ImportResolution,
    workspace: &crate::codebase::workspace_resolution::IndexedWorkspaceMap,
    reverse: &EdgeMap,
    (linked, pure_barrels): (&FxHashSet<&Path>, Option<&FxHashSet<FileNode>>),
) -> (Vec<Edge>, SelectorImportSites) {
    let interner = &edge_inputs.interner;
    let mut exports: FxHashSet<NodeId> = fx_set();
    for path in linked {
        let Some(symbols) = facts.get_ts_facts(path).and_then(|f| f.symbols.as_ref()) else {
            continue;
        };
        for export in symbols.exports.iter().filter(|export| export.name != "*") {
            exports.insert(NodeId::symbol_in(
                interner,
                path,
                export_symbol_name(export),
            ));
        }
    }
    let mut importer_paths: Vec<&Path> = Vec::new();
    for path in linked {
        let node = NodeId::file_in(interner, path);
        for (neighbor, _) in reverse.get(&node).into_iter().flatten() {
            if let NodeId::File(importer) = neighbor {
                // Pure barrels already relay export names to their importers.
                if !pure_barrels.is_some_and(|pure| pure.contains(importer)) {
                    importer_paths.push(importer.as_ref());
                }
            }
        }
    }
    importer_paths.sort();
    importer_paths.dedup();
    let results: Vec<_> = importer_paths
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
                visible_files: edge_inputs.graph_files,
                graph_files: edge_inputs.graph_files,
                interner,
            };
            Some(collect_pure_barrel_consumer(
                inputs,
                file_facts,
                linked,
                &exports,
                NamedReexport::RelaySymbol,
                true,
            ))
        })
        .collect();
    let mut edges = Vec::new();
    let mut sites = SelectorImportSites::default();
    for (consumer_edges, consumer_sites) in results {
        edges.extend(consumer_edges);
        sites.extend(consumer_sites);
    }
    // A relay module that does not call the helper is not in `linked`, so its
    // importers were not visited above. Name those imports too. KeepFile stops
    // the relay from chaining.
    let mut relay_paths: Vec<&Path> = edges
        .iter()
        .filter_map(|(from, _, kind)| match (kind, from) {
            (EdgeKind::SymbolReexport, NodeId::Symbol { file, .. })
                if !linked.contains(file.as_ref()) =>
            {
                Some(file.as_ref())
            }
            _ => None,
        })
        .collect();
    relay_paths.sort();
    relay_paths.dedup();
    if relay_paths.is_empty() {
        return (edges, sites);
    }
    let relay_set: FxHashSet<&Path> = relay_paths.iter().copied().collect();
    let mut relay_exports: FxHashSet<NodeId> = fx_set();
    for path in &relay_paths {
        let Some(symbols) = facts
            .get_ts_facts(path)
            .and_then(|facts| facts.symbols.as_ref())
        else {
            continue;
        };
        for export in symbols.exports.iter().filter(|export| export.name != "*") {
            relay_exports.insert(NodeId::symbol_in(
                interner,
                path,
                export_symbol_name(export),
            ));
        }
    }
    let mut relay_importers: Vec<&Path> = Vec::new();
    for path in &relay_paths {
        let node = NodeId::file_in(interner, path);
        for (neighbor, _) in reverse.get(&node).into_iter().flatten() {
            if let NodeId::File(importer) = neighbor {
                if pure_barrels.is_some_and(|pure| pure.contains(importer)) {
                    continue;
                }
                relay_importers.push(importer.as_ref());
            }
        }
    }
    relay_importers.sort();
    relay_importers.dedup();
    let relay_results: Vec<_> = relay_importers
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
                visible_files: edge_inputs.graph_files,
                graph_files: edge_inputs.graph_files,
                interner,
            };
            Some(collect_pure_barrel_consumer(
                inputs,
                file_facts,
                &relay_set,
                &relay_exports,
                NamedReexport::KeepFile,
                true,
            ))
        })
        .collect();
    for (consumer_edges, consumer_sites) in relay_results {
        edges.extend(consumer_edges);
        sites.extend(consumer_sites);
    }
    (edges, sites)
}
