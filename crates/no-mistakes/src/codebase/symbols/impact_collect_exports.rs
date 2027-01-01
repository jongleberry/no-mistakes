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
    imports: &SplitImports<'_>,
    target_file: &Path,
    root: &Path,
    definition: &SymbolLocation,
    interner: &crate::codebase::analysis_session::PathInterner,
    split_paths: &mut BTreeSet<NodeId>,
) -> (Vec<SymbolLocation>, BTreeSet<NodeId>, Vec<NodeId>) {
    let PreparedReportContext { graph, facts, .. } = imports.context;
    let mut exports = binding_exports(facts, target_file, definition);
    let mut export_nodes = BTreeSet::new();
    let mut frontier = Vec::new();
    let file = NodeId::file_in(interner, target_file);
    for export in &exports {
        let node = NodeId::symbol_in(interner, target_file, &export.symbol);
        if export_nodes.insert(node.clone()) {
            frontier.push((node, export.symbol.clone(), false));
            frontier.push((file.clone(), export.symbol.clone(), false));
        }
    }
    let mut targets: Vec<_> = export_nodes.iter().cloned().collect();
    while let Some((node, current_symbol, split)) = frontier.pop() {
        if let Some(neighbors) = graph.dependents_of_node(&node) {
            for (neighbor, _) in neighbors {
                let NodeId::Symbol { file, symbol, .. } = neighbor else {
                    for (function, name) in imports.split_functions(neighbor, &node, &current_symbol, interner) {
                        if export_nodes.insert(function.clone()) {
                            split_paths.insert(function.clone());
                            targets.push(function.clone());
                            frontier.push((function, name.clone(), true));
                            frontier.push((neighbor.clone(), name, true));
                        }
                    }
                    continue;
                };
                // An import rejected for one name may re-export another alias.
                if !export_nodes.contains(neighbor) {
                    if let Some(location) = export_location(facts, file, root, symbol, true)
                        .ok()
                        .flatten()
                    {
                        let local_import_export =
                            local_import_export(imports, file, symbol, &current_symbol, &node);
                        if location.kind == "re-export" || local_import_export.is_some() {
                            let declaration = local_import_export == Some(Relay::LocalFunction);
                            let split = split || declaration || local_import_export == Some(Relay::SplitSpecifier);
                            if split {
                                split_paths.insert(neighbor.clone());
                            }
                            frontier.push((neighbor.clone(), symbol.to_string(), split));
                            frontier.push((
                                NodeId::file_in(interner, file.clone()),
                                symbol.to_string(),
                                split,
                            ));
                            // A declaration is a caller target but does not
                            // itself publish the imported type.
                            if !declaration {
                                exports.insert(location);
                            }
                            export_nodes.insert(neighbor.clone());
                        }
                    }
                }
            }
        }
    }
    (exports.into_iter().collect(), export_nodes, targets)
}

#[derive(PartialEq)]
enum Relay {
    LocalFunction,
    Ordinary,
    SplitSpecifier,
}

// The declaration and its barrels can carry the impact of a type change
// even when the declaration exports only the function.
fn local_import_export(
    imports: &SplitImports<'_>,
    file: &Path,
    symbol: &str,
    current_symbol: &str,
    current: &NodeId,
) -> Option<Relay> {
    let facts = imports.context.facts.get(file)?;
    let symbols = facts.symbols.as_ref()?;
    let mut candidates = symbols.exports.iter().filter(|export| {
        !matches!(export.kind, ExportKind::ReExport { .. })
            && export_name(&export.kind, &export.name) == symbol
    });
    let first = candidates.next()?;
    let selected = if first.separate_from_type_import(symbols) {
        // A call to a different dependency inside this function must still
        // reach all of its callers, even if the dependency has the same name.
        let local = first.local.as_ref().unwrap_or(&first.name);
        let owner = current.as_file()?;
        if !symbols.imports.iter().any(|import| {
            import.is_type_only && import.local == *local && import.imported == current_symbol
                && imports.resolves_to(file, import, owner)
        }) {
            return None;
        }
        let Some(ty) = candidates.find(|export| export.is_type_only) else {
            return Some(Relay::LocalFunction);
        };
        ty
    } else {
        first
    };
    let local = selected.local.as_ref().unwrap_or(&selected.name);
    let direct = symbols.imports.iter().any(|import| {
        import.local == *local && (import.imported == current_symbol || import.imported == "*")
    });
    if direct && selected.is_type_only && symbols.functions_beside_type_imports.contains(local) {
        return Some(Relay::SplitSpecifier);
    }
    (direct || value_alias_export(facts.source.as_ref()?, &symbols.imports, symbol, current_symbol))
        .then_some(Relay::Ordinary)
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
