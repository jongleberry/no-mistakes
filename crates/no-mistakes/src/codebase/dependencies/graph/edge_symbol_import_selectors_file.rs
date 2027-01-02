fn erased_type_import(file_facts: &crate::codebase::ts_source::facts::TsFileFacts, local: &str) -> bool {
    let Some(module) = file_facts.module_bindings.as_deref() else {
        return false;
    };
    module.bindings.iter().any(|binding| {
        binding.imported
            && binding.name == local
            && binding.references.iter().any(|reference| reference.type_only)
            && !binding.references.iter().any(|reference| reference.runtime)
    })
}

fn collect_symbol_import_selectors_file(
    inputs: ExportEdgeInputs<'_>,
    file_facts: &crate::codebase::ts_source::facts::TsFileFacts,
    export_edges: &[Edge],
    exported: &ExportedSymbols,
    imports: bool,
) -> (Vec<Edge>, SelectorImportSites) {
    let mut edges = Vec::new();
    let mut sites = SelectorImportSites::default();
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
    let mut relay_edges = export_edges.to_vec();
    collect_export_reference_edges(inputs, &imported_symbols, &namespaces, &mut relay_edges);
    collect_selector_relay_edges(inputs, relay_edges, exported, &mut edges, &mut sites);
    let mut alias_locals = fx_map();
    let mut aliases_seen = fx_set();
    for export in &inputs.symbols.exports {
        // One specifier gives two exports when its name has a value and a type.
        if !matches!(export.kind, ExportKind::ReExport { .. })
            && !export.separate_from_type_import(inputs.symbols)
            && aliases_seen.insert((export_local_name(export), export_symbol_name(export)))
        {
            *alias_locals
                .entry(export_local_name(export))
                .or_insert(0usize) += 1;
        }
    }
    let mut referenced = fx_map();
    for reference in file_facts
        .function_calls()
        .iter()
        .chain(file_facts.symbol_references())
    {
        let root = reference
            .callee
            .split('.')
            .next()
            .unwrap_or(&reference.callee);
        *referenced.entry(root).or_insert(0usize) += 1;
    }
    let verbatim_module_syntax = !inputs.symbols.imports.is_empty()
        && !is_declaration_path(inputs.path)
        && inputs.resolver.verbatim_module_syntax(inputs.path);
    for import in &inputs.symbols.imports {
        // CommonJS `require()` and TS `import x = require(...)` are handled
        // separately by `collect_dynamic_and_side_effect_selectors` and
        // `module_facts` unsupported diagnostics, not ESM selector edges.
        if import.is_require {
            continue;
        }
        let type_only = import.is_type_only
            || (!verbatim_module_syntax && erased_type_import(file_facts, &import.local));
        let load = selector_load_kind(type_only);
        let Some(target) = selector_target(&inputs, &import.source, load) else {
            selector_unknown(
                &inputs,
                &import.source,
                import.line as usize,
                "unresolved module selector",
                load,
                &mut edges,
                &mut sites,
            );
            continue;
        };
        // Assets cannot own any TS/JS production export in this catalog.
        if !is_indexable(&target) {
            continue;
        }
        if import.imported == "*" {
            if let Some((values, types)) = namespace_selector_members(
                &inputs, file_facts, &import.source, &import.local, &target, type_only,
            ) {
                if !values.is_empty() {
                    let names: Vec<_> = values.iter().map(String::as_str).collect();
                    push_dynamic_selectors(
                        &inputs, &import.source, import.line as usize, &names,
                        exported, &mut edges, &mut sites,
                    );
                }
                if !types.is_empty() {
                    let type_target = if type_only {
                        Some(target)
                    } else {
                        selector_target(&inputs, &import.source, ImportKind::Type)
                            .filter(|path| is_indexable(path))
                    };
                    let line = import.line.max(1) as usize;
                    if let Some(path) = type_target {
                        if !import.is_type_only {
                            sites.type_targets.entry(inputs.path.to_owned()).or_default()
                                .insert(import.source.clone(), path.clone());
                        }
                        for name in types {
                            let site = SelectorImportSite {
                                line,
                                specifier: import.source.clone(),
                                reason: "unresolved named selector",
                            };
                            push_type_selector(&inputs, &path, name, site, exported, &mut edges, &mut sites);
                        }
                    } else {
                        selector_unknown(&inputs, &import.source, line, "type import selector",
                            ImportKind::Type, &mut edges, &mut sites);
                    }
                }
                continue;
            }
            selector_unknown(
                &inputs,
                &import.source,
                import.line as usize,
                "namespace selector",
                load,
                &mut edges,
                &mut sites,
            );
        } else if alias_locals.get(&import.local).is_none_or(|aliases| {
            // Export specifiers themselves appear once in symbol references.
            referenced.get(import.local.as_str()).copied().unwrap_or(0) > *aliases
        }) {
            if type_only && !import.is_type_only {
                sites.type_targets.entry(inputs.path.to_owned()).or_default()
                    .insert(import.source.clone(), target.clone());
            }
            let symbol = NodeId::symbol_in(inputs.interner, &target, &import.imported);
            if !exported.contains(&symbol, type_only) {
                selector_unknown_symbol(
                    &inputs,
                    &target,
                    &import.imported,
                    SelectorImportSite {
                        line: import.line.max(1) as usize,
                        specifier: import.source.clone(),
                        reason: "unresolved named selector",
                    },
                    &mut edges,
                    &mut sites,
                );
            }
            edges.push((
                NodeId::file_in(inputs.interner, inputs.path),
                symbol,
                if type_only {
                    EdgeKind::SymbolTypeImport
                } else {
                    EdgeKind::SymbolImport
                },
            ));
        }
    }
    collect_reexport_selector_sites(&inputs, &mut edges, &mut sites);
    collect_type_import_selectors(&inputs, file_facts, exported, &mut edges, &mut sites);
    collect_dynamic_and_side_effect_selectors(
        &inputs, file_facts, exported, &mut edges, &mut sites, imports,
    );

    (edges, sites)
}
