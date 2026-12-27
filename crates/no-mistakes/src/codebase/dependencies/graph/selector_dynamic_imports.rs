/// Export names proven for a dynamic `import()` site, keyed by specifier and
/// line. Imports carry no byte offsets, so a site where any same-line,
/// same-specifier runtime occurrence is unproven stays unknown.
fn proven_dynamic_selectors<'a>(
    inputs: &ExportEdgeInputs<'_>,
    facts: &'a crate::codebase::ts_source::facts::TsFileFacts,
) -> FxHashMap<(&'a str, u32), Vec<&'a str>> {
    let (Some(module), Some(source)) = (&facts.module_bindings, facts.source.as_deref()) else {
        return fx_map();
    };
    let mut sites: FxHashMap<(&str, u32), Option<Vec<&str>>> = fx_map();
    for load in module
        .loads
        .iter()
        .filter(|load| load.kind == "dynamicImport")
    {
        let line =
            crate::codebase::ts_source::byte_offset_to_line(source, load.span.start as usize);
        let proven = module
            .dynamic_import_selectors
            .iter()
            .find(|(start, _, _)| *start == load.span.start)
            .filter(|(_, _, calls)| {
                calls.is_empty()
                    || selector_target(inputs, &load.specifier, ImportKind::Dynamic)
                        .is_some_and(|target| receiver_safe(inputs, &target, calls))
            })
            .map(|(_, names, _)| names.iter().map(String::as_str).collect::<Vec<_>>());
        let entry = sites
            .entry((load.specifier.as_str(), line))
            .or_insert(Some(Vec::new()));
        *entry = match (entry.take(), proven) {
            (Some(mut all), Some(names)) => {
                all.extend(names);
                Some(all)
            }
            _ => None,
        };
    }
    sites
        .into_iter()
        .filter_map(|(site, names)| Some((site, names?)))
        .collect()
}

/// Records each proven name of a dynamic import as a runtime symbol consumer.
/// Returns false when the specifier does not resolve to an indexable file, so
/// the caller keeps its unknown-selector advisory.
fn push_dynamic_selectors(
    inputs: &ExportEdgeInputs<'_>,
    specifier: &str,
    line: usize,
    names: &[&str],
    exported: &ExportedSymbols,
    edges: &mut Vec<Edge>,
    sites: &mut SelectorImportSites,
) -> bool {
    let Some(target) = selector_target(inputs, specifier, ImportKind::Dynamic).filter(|path| is_indexable(path)) else {
        return false;
    };
    for name in names {
        let symbol = NodeId::symbol_in(inputs.interner, &target, name);
        if !exported.contains(&symbol, false) {
            let site = SelectorImportSite {
                line,
                specifier: specifier.to_string(),
                reason: "unresolved named selector",
            };
            selector_unknown_symbol(inputs, &target, name, site, edges, sites);
        }
        edges.push((
            NodeId::file_in(inputs.interner, inputs.path),
            symbol,
            EdgeKind::SymbolImport,
        ));
    }
    true
}

fn collect_dynamic_and_side_effect_selectors(
    inputs: &ExportEdgeInputs<'_>,
    file_facts: &crate::codebase::ts_source::facts::TsFileFacts,
    exported: &ExportedSymbols,
    edges: &mut Vec<Edge>,
    sites: &mut SelectorImportSites,
    imports: bool,
) {
    let mock_sites = typed_mock_import_sites(file_facts);
    let proven_sites = proven_dynamic_selectors(inputs, file_facts);
    let folded_sites = folded_import_sites(inputs, file_facts, exported, edges, sites, imports);
    let requires = collect_literal_requires(inputs, file_facts, exported, edges, sites);
    for (index, import) in file_facts.imports.iter().enumerate() {
        // Loader calls contribute file edges. The semantic pass above owns
        // their selectors and diagnostics, including escaped loaders.
        if file_facts.is_loader_read(index) {
            continue;
        }
        if !import.computed && import.kind == ImportKind::Require
            && requires.contains(&(import.specifier.as_str(), import.line))
        {
            continue;
        }
        if import.kind == ImportKind::Static && import.side_effect_only && !import.computed {
            if let Some(target) = selector_target(inputs, &import.specifier, import.kind) {
                if is_indexable(&target) {
                    sites.side_effect_imports.insert((
                        FileNode::new(inputs.interner.intern_path(inputs.path)),
                        FileNode::new(inputs.interner.intern_path(&target)),
                    ));
                }
            }
            continue;
        }
        if is_computed_glob(file_facts, import) {
            continue;
        }
        if import.computed
            && import.kind == ImportKind::Dynamic
            && folded_sites.contains(&(import.specifier.as_str(), import.line))
        {
            continue;
        }
        if !import.computed
            && import.kind == ImportKind::Dynamic
            && mock_sites.contains(&(import.specifier.as_str(), import.line))
        {
            continue;
        }
        if !import.computed && import.kind == ImportKind::Dynamic {
            let proven = proven_sites.get(&(import.specifier.as_str(), import.line));
            if proven.is_some_and(|names| {
                push_dynamic_selectors(
                    inputs,
                    &import.specifier,
                    import.line as usize,
                    names,
                    exported,
                    edges,
                    sites,
                )
            }) {
                continue;
            }
        }
        if import.computed || matches!(import.kind, ImportKind::Dynamic | ImportKind::Require) {
            selector_unknown(
                inputs,
                &import.specifier,
                import.line as usize,
                "dynamic or require selector",
                import.kind,
                edges,
                sites,
            );
        }
    }
}
