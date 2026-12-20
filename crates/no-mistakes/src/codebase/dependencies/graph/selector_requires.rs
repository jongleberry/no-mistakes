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
        let Some(symbols) = inputs
            .facts
            .get_ts_facts(&target)
            .and_then(|facts| facts.symbols.as_ref())
        else {
            continue;
        };
        let selected = module.require_selectors.get(&load.span.start);
        for export in &symbols.exports {
            if selected.is_some_and(|names| !names.contains(&export.name)) {
                continue;
            }
            let symbol = NodeId::symbol_in(inputs.interner, &target, &export.name);
            if exported.contains(&symbol, false) {
                edges.push((
                    NodeId::file_in(inputs.interner, inputs.path),
                    symbol,
                    EdgeKind::SymbolImport,
                ));
            }
        }
    }
    handled
}
