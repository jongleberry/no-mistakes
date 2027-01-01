fn collect_star_reexport_edges_with_provenance(
    inputs: &ExportEdgeInputs<'_>,
    edges: &mut Vec<Edge>,
    mut provenance: Option<&mut StarReexportProvenance>,
) {
    let shadowed_exports = explicit_export_keys(inputs.symbols);
    let mut candidates = Vec::new();
    for export in &inputs.symbols.exports {
        let ExportKind::ReExport { source, imported } = &export.kind else {
            continue;
        };
        if imported != "*" || export.name != "*" {
            continue;
        }
        let target = resolve_star_source(inputs, inputs.path, source, export);
        let Some((target, source_kind)) = target else {
            continue;
        };
        let mut walk = StarReexportWalk::new(provenance.is_some());
        let kind = StarReexportKind {
            export_is_type_only: export.is_type_only,
            source_kind,
        };
        collect_star_reexport_target(inputs, &target, &shadowed_exports, kind, &mut walk);
        candidates.extend(walk.into_candidates(&target));
    }
    for candidate in agreed_star_reexport_candidates(inputs, candidates) {
        push_star_reexport_candidate_edges(inputs, candidate, edges, provenance.as_deref_mut());
    }
}

fn star_visit_key(
    target: &Path,
    kind: StarReexportKind,
    shadowed_exports: &HashSet<StarExportKey>,
) -> StarReexportVisitKey {
    let mut shadow_key: Vec<_> = shadowed_exports
        .iter()
        .map(|key| (key.name.clone(), key.namespace.clone()))
        .collect();
    shadow_key.sort();
    (target.to_path_buf(), kind, shadow_key)
}

fn collect_star_reexport_target(
    inputs: &ExportEdgeInputs<'_>,
    target: &Path,
    shadowed_exports: &HashSet<StarExportKey>,
    kind: StarReexportKind,
    walk: &mut StarReexportWalk,
) {
    let initial_key = star_visit_key(target, kind, shadowed_exports);
    let (start_idx, _) = walk.intern_state(initial_key);
    collect_star_reexport_node(inputs, start_idx, target, shadowed_exports, kind, walk);
}

fn collect_star_reexport_node(
    inputs: &ExportEdgeInputs<'_>,
    node_idx: usize,
    current: &Path,
    current_shadowed: &HashSet<StarExportKey>,
    current_kind: StarReexportKind,
    walk: &mut StarReexportWalk,
) {
    if !walk.collect_provenance && current == inputs.path {
        return;
    }
    let Some(target_symbols) = inputs
        .facts
        .get_ts_facts(current)
        .and_then(|facts| facts.symbols.as_ref())
    else {
        return;
    };
    for target_export in &target_symbols.exports {
        if target_export.name == "*" {
            if let Some((nested, nested_kind, nested_shadowed)) = resolve_nested_star_reexport(
                inputs,
                current,
                target_export,
                current_shadowed,
                current_kind,
            ) {
                let next_key = star_visit_key(&nested, nested_kind, &nested_shadowed);
                let (next_idx, is_new) = walk.intern_state(next_key);
                walk.parents[next_idx].push(node_idx);
                if is_new {
                    collect_star_reexport_node(
                        inputs,
                        next_idx,
                        &nested,
                        &nested_shadowed,
                        nested_kind,
                        walk,
                    );
                }
            }
        } else if let Some(leaf) =
            collect_concrete_star_reexport(current, target_export, current_shadowed, current_kind)
        {
            walk.record_leaf(node_idx, leaf);
        }
    }
}

fn collect_concrete_star_reexport(
    target: &Path,
    target_export: &crate::codebase::ts_symbols::Export,
    shadowed_exports: &HashSet<StarExportKey>,
    reexport_kind: StarReexportKind,
) -> Option<StarLeafKey> {
    if reexport_kind.export_is_type_only && !export_has_type_namespace(target_export) {
        return None;
    }
    let reexported_symbol = export_symbol_name(target_export);
    let export_key = star_export_key(target_export, reexport_kind.export_is_type_only);
    if reexported_symbol == "default" || shadowed_exports.contains(&export_key) {
        return None;
    }
    let kind = with_type_only_edge_kind(
        reexport_kind.source_kind,
        target_export.is_type_only || reexport_kind.export_is_type_only,
    );
    Some(StarLeafKey {
        target: target.to_path_buf(),
        symbol: reexported_symbol,
        export_key,
        kind,
    })
}

fn export_has_type_namespace(export: &crate::codebase::ts_symbols::Export) -> bool {
    export.is_type_only || matches!(export.kind, ExportKind::Class | ExportKind::Enum)
}

fn resolve_nested_star_reexport(
    inputs: &ExportEdgeInputs<'_>,
    target: &Path,
    export: &crate::codebase::ts_symbols::Export,
    shadowed_exports: &HashSet<StarExportKey>,
    reexport_kind: StarReexportKind,
) -> Option<(PathBuf, StarReexportKind, HashSet<StarExportKey>)> {
    let ExportKind::ReExport { source, imported } = &export.kind else {
        return None;
    };
    if imported != "*" {
        return None;
    }
    let (nested, nested_kind) = resolve_star_source(inputs, target, source, export)?;
    let source_kind = with_type_only_edge_kind(
        nested_kind,
        matches!(
            reexport_kind.source_kind,
            EdgeKind::TypeImport | EdgeKind::WorkspaceTypeImport
        ) || export.is_type_only,
    );
    let kind = StarReexportKind {
        export_is_type_only: reexport_kind.export_is_type_only || export.is_type_only,
        source_kind,
    };
    let nested_shadowed_exports = shadowed_with_explicit_exports(shadowed_exports, inputs, target);
    Some((nested, kind, nested_shadowed_exports))
}

fn resolve_star_source(
    inputs: &ExportEdgeInputs<'_>,
    from: &Path,
    source: &str,
    export: &crate::codebase::ts_symbols::Export,
) -> Option<(PathBuf, EdgeKind)> {
    if let Some(target) = inputs.resolver.resolve(source, from) {
        inputs
            .graph_files
            .visible_path(&target)
            .map(|target| (target.to_path_buf(), symbol_edge_kind(export.is_type_only)))
    } else {
        symbol_workspace_target(inputs.resolver,
                inputs.workspace,
                source, from, inputs.visible_files, export.import_kind(),
            )
            .and_then(|target| inputs.graph_files.visible_path(&target).map(Path::to_path_buf))
            .map(|target| (target, workspace_symbol_edge_kind(export.is_type_only)))
    }
}

fn shadowed_with_explicit_exports(
    shadowed_exports: &HashSet<StarExportKey>,
    inputs: &ExportEdgeInputs<'_>,
    target: &Path,
) -> HashSet<StarExportKey> {
    let mut shadowed_exports = shadowed_exports.clone();
    if let Some(symbols) = inputs
        .facts
        .get_ts_facts(target)
        .and_then(|facts| facts.symbols.as_ref())
    {
        shadowed_exports.extend(explicit_export_keys(symbols));
    }
    shadowed_exports
}
