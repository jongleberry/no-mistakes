fn collect_pure_barrel_reexports(inputs: ExportEdgeInputs<'_>) -> (Vec<Edge>, SelectorImportSites) {
    let mut raw_edges = Vec::new();
    let mut provenance = StarReexportProvenance::default();
    collect_export_edges_with_provenance(
        inputs,
        &mut Vec::new(),
        &mut HashMap::new(),
        &mut raw_edges,
        Some(&mut provenance),
    );
    let imported_symbols = imported_symbol_map(
        inputs.path,
        inputs.symbols,
        inputs.resolver,
        inputs.workspace,
        inputs.visible_files,
        inputs.graph_files,
        inputs.interner,
    );
    let namespaces = namespace_import_map(
        inputs.path,
        inputs.symbols,
        inputs.resolver,
        inputs.workspace,
        inputs.visible_files,
        inputs.graph_files,
        inputs.interner,
    );
    collect_export_reference_edges(inputs, &imported_symbols, &namespaces, &mut raw_edges);
    let mut edges = Vec::new();
    let mut sites = SelectorImportSites::default();
    sites.extend_star_provenance(provenance);
    let barrel_file = FileNode::new(inputs.interner.intern_path(inputs.path));
    for (from, to, relay_kind) in raw_edges {
        let NodeId::Symbol {
            symbol: export_name,
            ..
        } = &from
        else {
            continue;
        };
        if matches!(to, NodeId::Symbol { .. }) {
            let type_only = matches!(
                relay_kind,
                EdgeKind::TypeImport | EdgeKind::WorkspaceTypeImport
            ) || inputs
                .symbols
                .exports
                .iter()
                .any(|export| export.is_type_only && export.name == **export_name);
            let kind = if type_only {
                EdgeKind::SymbolTypeReexport
            } else {
                EdgeKind::SymbolReexport
            };
            edges.push((from, to, kind));
        } else if let NodeId::File(target) = to {
            sites
                .unknown_symbol_targets
                .insert((barrel_file.clone(), target));
        }
    }
    (edges, sites)
}

fn collect_pure_barrel_consumer(
    inputs: ExportEdgeInputs<'_>,
    file_facts: &crate::codebase::ts_source::facts::TsFileFacts,
    pure_barrel_set: &FxHashSet<&Path>,
    barrel_exports: &FxHashSet<NodeId>,
    named_reexport: NamedReexport,
    name_type_references: bool,
) -> (Vec<Edge>, SelectorImportSites) {
    let mut edges = Vec::new();
    let mut relay_edges = Vec::new();
    let mut sites = SelectorImportSites::default();
    let importer_file = FileNode::new(inputs.interner.intern_path(inputs.path));
    let mut push_named = |target: &Path, name: &str, is_type_only: bool| {
        let target_file = FileNode::new(inputs.interner.intern_path(target));
        if name == "*" {
            sites
                .unknown_symbol_targets
                .insert((importer_file.clone(), target_file));
            return;
        }
        let symbol = NodeId::symbol_in(inputs.interner, target, name);
        if !barrel_exports.contains(&symbol) {
            sites
                .unknown_symbol_targets
                .insert((importer_file.clone(), target_file));
            return;
        }
        edges.push((
            NodeId::File(importer_file.clone()),
            symbol,
            if is_type_only {
                EdgeKind::SymbolTypeImport
            } else {
                EdgeKind::SymbolImport
            },
        ));
    };
    for import in &inputs.symbols.imports {
        let Some(target) = selector_target(&inputs, &import.source, import.import_kind()) else {
            continue;
        };
        if pure_barrel_set.contains(target.as_path()) {
            push_named(&target, &import.imported, import.is_type_only);
        }
    }
    for export in &inputs.symbols.exports {
        if let ExportKind::ReExport { source, imported } = &export.kind {
            let Some(target) = selector_target(&inputs, source, export.import_kind()) else {
                continue;
            };
            if pure_barrel_set.contains(target.as_path()) {
                if named_reexport == NamedReexport::RelaySymbol {
                    if let Some(edge) = named_reexport_edge(
                        &inputs,
                        file_facts,
                        &export.name,
                        imported,
                        export.is_type_only,
                        &target,
                    ) {
                        relay_edges.push(edge);
                        continue;
                    }
                }
                push_named(&target, imported, export.is_type_only);
            }
        }
    }
    for imp in &file_facts.imports {
        if !imp.side_effect_only {
            continue;
        }
        let Some(target) = selector_target(&inputs, &imp.specifier, imp.kind) else {
            continue;
        };
        if pure_barrel_set.contains(target.as_path()) {
            sites.side_effect_imports.insert((
                importer_file.clone(),
                FileNode::new(inputs.interner.intern_path(&target)),
            ));
        }
    }
    for (start, specifier, kind) in &file_facts.namespaces.literal_import_spans {
        let Some(target) = selector_target(&inputs, specifier, *kind) else {
            continue;
        };
        if !pure_barrel_set.contains(target.as_path()) {
            continue;
        }
        if !name_type_references
            && *kind == ImportKind::Dynamic
            && collect_lazy_barrel(
                &inputs,
                file_facts,
                *start,
                &target,
                barrel_exports,
                &mut edges,
                &mut sites,
            )
        {
            continue;
        }
        if name_type_references && *kind == ImportKind::Type {
            if let Some(named) =
                type_reference_edges(&inputs, file_facts, specifier, &target, barrel_exports)
            {
                for edge in named {
                    if !edges.contains(&edge) {
                        edges.push(edge);
                    }
                }
                continue;
            }
        }
        sites.unknown_symbol_targets.insert((
            importer_file.clone(),
            FileNode::new(inputs.interner.intern_path(&target)),
        ));
    }
    edges.extend(relay_edges);
    (edges, sites)
}

include!("edge_lazy_barrel.rs");
