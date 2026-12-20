/// Use semantic load offsets to distinguish multiple requires on one line.
/// A module passed on as a value can expose every runtime export.
fn collect_literal_requires<'a>(
    inputs: &ExportEdgeInputs<'_>,
    facts: &'a crate::codebase::ts_source::facts::TsFileFacts,
    exported: &ExportedSymbols,
    edges: &mut Vec<Edge>,
    sites: &mut SelectorImportSites,
) -> FxHashSet<(&'a str, u32)> {
    let mut handled = FxHashSet::default();
    let Some(module) = &facts.module_bindings else {
        return handled;
    };
    let source = facts.source.as_deref().unwrap_or_default();
    for load in module
        .loads
        .iter()
        .filter(|load| load.kind == "require")
        .chain(&module.created_requires)
    {
        let line =
            crate::codebase::ts_source::byte_offset_to_line(source, load.span.start as usize);
        let specifier = load.specifier.as_str();
        handled.insert((specifier, line));
        let Some(target) = selector_target(inputs, specifier, WorkspaceLoadKind::Require) else {
            selector_unknown(
                inputs,
                specifier,
                line as usize,
                "unresolved module selector",
                WorkspaceLoadKind::Require,
                edges,
                sites,
            );
            continue;
        };
        let file = FileNode::new(inputs.interner.intern_path(&target));
        let Some(runtime) = exported.runtime.get(&file) else {
            continue;
        };
        let importer = NodeId::file_in(inputs.interner, inputs.path);
        if let Some((names, calls)) = module.require_selectors.get(&load.span.start) {
            if !receiver_safe(inputs, &target, calls) {
                selector_unknown(
                    inputs,
                    specifier,
                    line as usize,
                    "dynamic or require selector",
                    WorkspaceLoadKind::Require,
                    edges,
                    sites,
                );
                continue;
            }
            for name in names {
                let symbol = NodeId::symbol_in(inputs.interner, &target, name);
                if runtime.contains(&symbol) {
                    edges.push((importer.clone(), symbol, EdgeKind::SymbolImport));
                }
            }
        } else {
            edges.extend(
                runtime
                    .iter()
                    .map(|symbol| (importer.clone(), symbol.clone(), EdgeKind::SymbolImport)),
            );
        }
    }
    handled
}
