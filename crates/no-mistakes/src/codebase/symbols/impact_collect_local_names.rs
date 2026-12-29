fn target_local_names(
    symbols: &crate::codebase::ts_symbols::FileSymbols,
    file: &Path,
    target_symbols: &BTreeMap<PathBuf, BTreeSet<String>>,
    resolver: &dyn crate::codebase::ts_resolver::ImportResolution,
    workspace: &crate::codebase::workspace_resolution::IndexedWorkspaceMap,
    remapper: &crate::codebase::ts_source::FrozenPathRemapper,
) -> BTreeSet<String> {
    let mut names = BTreeSet::new();
    if let Some(exported_symbols) = target_symbols.get(file) {
        names.extend(symbols
            .exports
            .iter()
            .filter_map(|export| {
                if !matches!(export.kind, ExportKind::ReExport { .. })
                    && !export.is_type_only
                    && (exported_symbols.contains(&export.name)
                        || (exported_symbols.contains("default")
                            && matches!(export.kind, ExportKind::Default)))
                {
                    return Some(export.local.clone().unwrap_or_else(|| export.name.clone()));
                }
                None
            }));
        if names.is_empty() {
            names.extend(exported_symbols.clone());
        }
    }

    names.extend(imported_target_local_names(
        symbols,
        file,
        target_symbols,
        resolver,
        workspace,
        remapper,
        false,
    ));
    names
}

fn imported_target_local_names(
    symbols: &crate::codebase::ts_symbols::FileSymbols,
    file: &Path,
    target_symbols: &BTreeMap<PathBuf, BTreeSet<String>>,
    resolver: &dyn crate::codebase::ts_resolver::ImportResolution,
    workspace: &crate::codebase::workspace_resolution::IndexedWorkspaceMap,
    remapper: &crate::codebase::ts_source::FrozenPathRemapper,
    type_only: bool,
) -> BTreeSet<String> {
    symbols
        .imports
        .iter()
        .filter_map(|import| {
            if import.is_type_only != type_only {
                return None;
            }
            let targets = crate::codebase::dependencies::graph::resolve_module_reads(
                (&import.source, import.import_kind()),
                file,
                resolver,
                workspace,
                resolver.visible_files()?,
            );
            let exported_symbols = targets.into_iter().flatten()
                .filter_map(|(target, _)| target_symbols.get(&remapper.remap(&target)?))
                .flatten().collect::<BTreeSet<_>>();
            if exported_symbols.is_empty() {
                return None;
            }
            if import.imported == "*" {
                return Some(
                    exported_symbols
                        .iter()
                        .map(|symbol| format!("{}.{}", import.local, symbol))
                        .collect::<BTreeSet<_>>(),
                );
            }
            let member_names: BTreeSet<_> = exported_symbols
                .iter()
                .filter_map(|symbol| {
                    symbol
                        .strip_prefix(&format!("{}.", import.imported))
                        .map(|suffix| format!("{}.{}", import.local, suffix))
                })
                .collect();
            if !member_names.is_empty() {
                return Some(member_names);
            }
            exported_symbols
                .contains(&import.imported)
                .then(|| BTreeSet::from([import.local.clone()]))
        })
        .flatten()
        .collect()
}

fn exported_symbol_for_local(
    symbols: &crate::codebase::ts_symbols::FileSymbols,
    local: &str,
) -> Option<String> {
    // The extractor qualifies member bodies as Owner/member. Only the outer
    // binding can be exported by this module.
    let local = local.split_once('/').map_or(local, |(owner, _)| owner);
    symbols.exports.iter().find_map(|export| {
        if matches!(export.kind, ExportKind::ReExport { .. }) || export.is_type_only {
            return None;
        }
        (export.local.as_deref().unwrap_or(&export.name) == local).then(|| {
            if matches!(export.kind, ExportKind::Default) {
                "default".to_string()
            } else {
                export.name.clone()
            }
        })
    })
}

// Namespace and member matches produce qualified names, never a local binding
// for the selected export. Reuse the resolved names from the caller pass.
fn has_matching_binding(
    symbols: &crate::codebase::ts_symbols::FileSymbols,
    values: &BTreeSet<String>,
    types: &BTreeSet<String>,
) -> bool {
    if values.is_empty() && types.is_empty() {
        return false;
    }
    symbols.imports.iter().any(|import| {
        let names = if import.is_type_only { types } else { values };
        !import.is_require && import.imported != "*" && names.contains(&import.local)
    })
}

fn has_jsdoc_symbol_import(
    facts: &crate::codebase::ts_source::facts::TsFileFacts,
    file: &Path,
    target_symbols: &BTreeMap<PathBuf, BTreeSet<String>>,
    resolver: &dyn crate::codebase::ts_resolver::ImportResolution,
    workspace: &crate::codebase::workspace_resolution::IndexedWorkspaceMap,
    remapper: &crate::codebase::ts_source::FrozenPathRemapper,
) -> bool {
    let Some(visible) = resolver.visible_files() else { return false };
    let kind = crate::codebase::dependencies::extract::ImportKind::Type;
    facts.jsdoc.symbol_imports.iter().filter(|imp| imp.imported != "*").any(|imp| {
        crate::codebase::dependencies::graph::resolve_module_reads((&imp.source, kind), file, resolver, workspace, visible)
            .into_iter().flatten().any(|(target, _)| {
                remapper.remap(&target).and_then(|p| target_symbols.get(&p)).is_some_and(|n| n.contains(&imp.imported))
            })
    })
}

fn caller_names(
    context: &LocalCallerContext,
    symbols: &crate::codebase::ts_symbols::FileSymbols,
    file: &Path,
    targets: &BTreeMap<PathBuf, BTreeSet<String>>,
    resolver: &dyn crate::codebase::ts_resolver::ImportResolution,
) -> (BTreeSet<String>, BTreeSet<String>) {
    let values = target_local_names(
        symbols,
        file,
        targets,
        resolver,
        context.workspace,
        context.remapper,
    );
    let types = imported_target_local_names(
        symbols,
        file,
        targets,
        resolver,
        context.workspace,
        context.remapper,
        true,
    );
    (values, types)
}

// Type-only imports can match erased references, never runtime calls.
fn imported_type_references<'a>(
    facts: &'a crate::codebase::ts_source::facts::TsFileFacts,
    names: &'a BTreeSet<String>,
) -> impl Iterator<Item = &'a crate::codebase::dependencies::extract::FunctionCall> {
    facts
        .erased_references
        .iter()
        .map(|&index| &facts.symbol_references()[index])
        .filter(move |call| impact_collect_caller_helpers::matches_module_binding(call, facts))
        .filter(move |call| matches_local_callee(&call.callee, names))
}
