// Several public names can reference one binding without a graph edge between them.
fn binding_exports(
    facts: &TsFactMap,
    file: &Path,
    definition: &SymbolLocation,
) -> BTreeSet<SymbolLocation> {
    let mut exports = BTreeSet::from([definition.clone()]);
    let locals = facts
        .get(file)
        .and_then(|facts| facts.symbols.as_ref())
        .into_iter()
        .flat_map(|symbols| {
            // A CommonJS property name alone says nothing about the value it holds.
            let first_cjs = symbols.exports.len() - symbols.commonjs_exports;
            symbols.exports.iter().enumerate().filter_map(move |(index, export)| {
                (index < first_cjs || export.local.is_some()).then_some(export)
            })
        })
        .filter(|export| !matches!(export.kind, ExportKind::ReExport { .. }));
    let Some(target) = locals
        .clone()
        .find(|export| export_name(&export.kind, &export.name) == definition.symbol)
    else {
        return exports;
    };
    let binding = target.local.as_ref().unwrap_or(&target.name);
    for export in locals {
        if export.local.as_ref().unwrap_or(&export.name) == binding
            && export.is_type_only == target.is_type_only
            && export_name(&export.kind, &export.name) != definition.symbol
        {
            exports.insert(SymbolLocation {
                file: definition.file.clone(),
                symbol: export_name(&export.kind, &export.name).to_string(),
                line: export.line,
                kind: export_kind_str(&export.kind),
            });
        }
    }
    exports
}

fn export_paths(
    graph: &DepGraph,
    facts: &TsFactMap,
    target_file: &Path,
    root: &Path,
    definition: &SymbolLocation,
    interner: &crate::codebase::analysis_session::PathInterner,
) -> (Vec<SymbolLocation>, BTreeSet<NodeId>, Vec<NodeId>) {
    let mut exports = binding_exports(facts, target_file, definition);
    let mut export_nodes = BTreeSet::new();
    let mut frontier = Vec::new();
    let file = NodeId::file_in(interner, target_file);
    for export in &exports {
        let node = NodeId::symbol_in(interner, target_file, &export.symbol);
        if export_nodes.insert(node.clone()) {
            frontier.push((node, export.symbol.clone()));
            frontier.push((file.clone(), export.symbol.clone()));
        }
    }
    let targets = export_nodes.iter().cloned().collect();
    while let Some((node, current_symbol)) = frontier.pop() {
        if let Some(neighbors) = graph.dependents_of_node(&node) {
            for (neighbor, _) in neighbors {
                let NodeId::Symbol { file, symbol, .. } = neighbor else {
                    continue;
                };
                // An import rejected for one name may re-export another alias.
                if !export_nodes.contains(neighbor) {
                    if let Some(location) = export_location(facts, file, root, symbol, true)
                        .ok()
                        .flatten()
                    {
                        let local_import_export =
                            local_import_export(facts, file, symbol, &current_symbol);
                        if location.kind == "re-export" || local_import_export {
                            frontier.push((neighbor.clone(), symbol.to_string()));
                            frontier.push((
                                NodeId::file_in(interner, file.clone()),
                                symbol.to_string(),
                            ));
                            exports.insert(location);
                            export_nodes.insert(neighbor.clone());
                        }
                    }
                }
            }
        }
    }
    (exports.into_iter().collect(), export_nodes, targets)
}

fn local_import_export(facts: &TsFactMap, file: &Path, symbol: &str, current_symbol: &str) -> bool {
    facts
        .get(file)
        .and_then(|facts| Some((facts.source.as_ref()?, facts.symbols.as_ref()?)))
        .and_then(|(source, symbols)| {
            let selected = symbols.exports.iter().find(|export| {
                !matches!(export.kind, ExportKind::ReExport { .. })
                    && export_name(&export.kind, &export.name) == symbol
            })?;
            if selected.separate_from_type_import(symbols) {
                return None;
            }
            let local = selected.local.as_deref().unwrap_or(&selected.name);
            let direct_import_export = symbols.imports.iter().any(|import| {
                import.local == local
                    && (import.imported == current_symbol || import.imported == "*")
            });
            (direct_import_export
                || value_alias_export(source, &symbols.imports, symbol, current_symbol))
            .then_some(())
        })
        .is_some()
}

pub(super) fn value_alias_export(
    source: &str,
    imports: &[crate::codebase::ts_symbols::NamedImport],
    export_symbol: &str,
    target_symbol: &str,
) -> bool {
    imports.iter().any(|import| {
        if import.imported == target_symbol {
            return export_alias_assigned_to(source, export_symbol, &import.local);
        }
        if import.imported == "*" {
            let member = format!("{}.{}", import.local, target_symbol);
            return export_alias_assigned_to(source, export_symbol, &member);
        }
        false
    })
}

fn export_alias_assigned_to(source: &str, export_symbol: &str, value: &str) -> bool {
    ["const", "let", "var"].iter().any(|kind| {
        let prefix = format!("export {kind} {export_symbol} =");
        source.lines().any(|line| {
            let line = line.trim();
            let Some(rhs) = line.strip_prefix(&prefix).map(str::trim) else {
                return false;
            };
            rhs.trim_end_matches(';').trim() == value
        })
    })
}
