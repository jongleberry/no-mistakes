#[cfg(test)]
fn collect_star_reexport_edges(inputs: &ExportEdgeInputs<'_>, edges: &mut Vec<Edge>) {
    collect_star_reexport_edges_with_provenance(inputs, edges, None);
}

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
        let target = resolve_star_source(inputs, inputs.path, source, export.is_type_only);
        let Some((target, source_kind)) = target else {
            continue;
        };
        let mut walk = StarReexportWalk::new(&target);
        let kind = StarReexportKind {
            export_is_type_only: export.is_type_only,
            source_kind,
        };
        collect_star_reexport_target(inputs, &target, &shadowed_exports, kind, &mut walk);
        candidates.extend(walk.candidates);
    }
    for candidate in agreed_star_reexport_candidates(inputs, candidates) {
        push_star_reexport_candidate_edges(inputs, candidate, edges, provenance.as_deref_mut());
    }
}

fn collect_star_reexport_target(
    inputs: &ExportEdgeInputs<'_>,
    target: &Path,
    shadowed_exports: &HashSet<StarExportKey>,
    kind: StarReexportKind,
    walk: &mut StarReexportWalk<'_>,
) {
    let mut shadow_key: Vec<_> = shadowed_exports
        .iter()
        .map(|key| (key.name.clone(), key.namespace.clone()))
        .collect();
    shadow_key.sort();
    if !walk.visited.insert((target.to_path_buf(), kind, shadow_key)) {
        return;
    }
    let Some(target_symbols) = inputs
        .facts
        .get_ts_facts(target)
        .and_then(|facts| facts.symbols.as_ref())
    else {
        return;
    };
    for target_export in &target_symbols.exports {
        if target_export.name == "*" {
            collect_nested_star_reexport(
                inputs,
                target,
                target_export,
                shadowed_exports,
                kind,
                walk,
            );
        } else {
            collect_concrete_star_reexport(target, target_export, shadowed_exports, kind, walk);
        }
    }
}

fn collect_concrete_star_reexport(
    target: &Path,
    target_export: &crate::codebase::ts_symbols::Export,
    shadowed_exports: &HashSet<StarExportKey>,
    reexport_kind: StarReexportKind,
    walk: &mut StarReexportWalk<'_>,
) {
    if reexport_kind.export_is_type_only && !export_has_type_namespace(target_export) {
        return;
    }
    let reexported_symbol = export_symbol_name(target_export);
    let export_key = star_export_key(target_export, reexport_kind.export_is_type_only);
    if reexported_symbol == "default" || shadowed_exports.contains(&export_key) {
        return;
    }
    let kind = with_type_only_edge_kind(
        reexport_kind.source_kind,
        target_export.is_type_only || reexport_kind.export_is_type_only,
    );
    walk.candidates.push(StarReexportCandidate {
        target: target.to_path_buf(),
        symbol: reexported_symbol,
        export_key,
        kind,
        direct_star_targets: vec![walk.direct_target.to_path_buf()],
        via_barrels: walk.via_barrels.clone(),
    });
}

fn export_has_type_namespace(export: &crate::codebase::ts_symbols::Export) -> bool {
    export.is_type_only || matches!(export.kind, ExportKind::Class | ExportKind::Enum)
}

fn collect_nested_star_reexport(
    inputs: &ExportEdgeInputs<'_>,
    target: &Path,
    export: &crate::codebase::ts_symbols::Export,
    shadowed_exports: &HashSet<StarExportKey>,
    reexport_kind: StarReexportKind,
    walk: &mut StarReexportWalk<'_>,
) {
    let ExportKind::ReExport { source, imported } = &export.kind else {
        return;
    };
    if imported != "*" {
        return;
    }
    let nested = resolve_star_source(inputs, target, source, export.is_type_only);
    let Some((nested, nested_kind)) = nested else {
        return;
    };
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
    walk.via_barrels.push(target.to_path_buf());
    collect_star_reexport_target(inputs, &nested, &nested_shadowed_exports, kind, walk);
    walk.via_barrels.pop();
}

fn resolve_star_source(
    inputs: &ExportEdgeInputs<'_>,
    from: &Path,
    source: &str,
    is_type_only: bool,
) -> Option<(PathBuf, EdgeKind)> {
    if let Some(target) = inputs.resolver.resolve(source, from) {
        inputs
            .graph_files
            .visible_path(&target)
            .map(|target| (target.to_path_buf(), symbol_edge_kind(is_type_only)))
    } else {
        inputs
            .workspace
            .resolve_specifier_from_file_visible(source, from, inputs.visible_files)
            .and_then(|target| inputs.graph_files.visible_path(&target).map(Path::to_path_buf))
            .map(|target| (target, workspace_symbol_edge_kind(is_type_only)))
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
