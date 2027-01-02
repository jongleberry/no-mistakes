fn scoped_import_map_with_graph_files(
    imports: &[ExtractedImport],
    facts: Option<&dyn TsFactLookup>,
    path: &Path,
    resolver: &dyn ImportResolution,
    workspace: &crate::codebase::workspace_resolution::IndexedWorkspaceMap,
    graph_files: &GraphFiles,
    interner: &PathInterner,
) -> HashMap<String, Vec<(NodeId, EdgeKind)>> {
    const TOP_LEVEL_SIDE_EFFECT_SCOPE: &str = "";
    let mut map: HashMap<String, Vec<(NodeId, EdgeKind)>> = HashMap::new();
    let source = facts.and_then(|facts| facts.get_ts_facts(path));
    for (index, import) in imports.iter().enumerate() {
        if import.computed {
            continue;
        }
        let scope = if let Some(scope) = &import.function_scope {
            scope.as_str()
        } else if import.side_effect_only {
            TOP_LEVEL_SIDE_EFFECT_SCOPE
        } else {
            continue;
        };
        let Some((node, kind)) = import_target_with_graph_files(
            &import.specifier,
            import.kind,
            path,
            resolver,
            workspace,
            graph_files,
            interner,
        ) else {
            continue;
        };
        // Keep the file dependency, but connect the enclosing function
        // directly to the selected export when it is declared here. A
        // barrel or namespace may forward it under a different name.
        let selected = source.and_then(|source| source.namespaces.type_qualifiers.get(&index));
        let direct = selected.and_then(|name| {
            let target = node.as_file()?;
            let symbols = facts?.get_ts_facts(target)?.symbols.as_ref()?;
            symbols.exports.iter().find(|export| {
                export.name == *name && !export.is_type_only
                    && !matches!(export.kind, ExportKind::ReExport { .. })
            })?;
            Some(NodeId::symbol_in(interner, target, name.clone()))
        });
        map.entry(scope.to_string()).or_default().push((direct.unwrap_or(node), kind));
    }
    for imports in map.values_mut() {
        imports.sort();
        imports.dedup();
    }
    map
}

fn import_target_with_graph_files(
    specifier: &str,
    kind: ImportKind,
    path: &Path,
    resolver: &dyn ImportResolution,
    workspace: &crate::codebase::workspace_resolution::IndexedWorkspaceMap,
    graph_files: &GraphFiles,
    interner: &PathInterner,
) -> Option<(NodeId, EdgeKind)> {
    let edge_kind = match kind {
        ImportKind::Static => EdgeKind::Import,
        ImportKind::Type => EdgeKind::TypeImport,
        ImportKind::Dynamic => EdgeKind::DynamicImport,
        ImportKind::Require => EdgeKind::Require,
        ImportKind::RequireResolve => EdgeKind::RequireResolve,
    };
    if let Some(target) = resolver.resolve(specifier, path) {
        let target = graph_files.visible_path(&target)?;
        let edge_kind = if is_indexable(target) {
            edge_kind
        } else if kind == ImportKind::Type {
            return None;
        } else if kind == ImportKind::RequireResolve {
            EdgeKind::RequireResolve
        } else {
            EdgeKind::AssetImport
        };
        return Some((NodeId::file_in(interner, target), edge_kind));
    }
    if let Some(target) = symbol_workspace_target(resolver, workspace,
        specifier,
        path,
        graph_files,
        kind,
    ) {
        let target = graph_files.visible_path(&target)?;
        let edge_kind = match kind {
            ImportKind::Type => EdgeKind::WorkspaceTypeImport,
            ImportKind::RequireResolve => EdgeKind::RequireResolve,
            _ => EdgeKind::WorkspaceImport,
        };
        return Some((NodeId::file_in(interner, target), edge_kind));
    }
    if workspace.recognizes_specifier_from(specifier, path) {
        return None;
    }
    bare_module_node_in(interner, specifier).map(|node| (node, edge_kind))
}
