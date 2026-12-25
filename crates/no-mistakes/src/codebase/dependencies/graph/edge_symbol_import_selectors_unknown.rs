fn selector_unknown(
    inputs: &ExportEdgeInputs<'_>,
    source: &str,
    line: usize,
    reason: &'static str,
    load: WorkspaceLoadKind,
    edges: &mut Vec<Edge>,
    sites: &mut SelectorImportSites,
) {
    let target = if let Some(target) = selector_target(inputs, source, load) {
        // Assets cannot own TS/JS production exports.
        if !is_indexable(&target) {
            return;
        }
        NodeId::file_in(inputs.interner, target)
    } else if existing_asset(inputs, source) {
        return;
    } else if source.starts_with('.')
        || source.starts_with('/')
        || Path::new(source).is_absolute()
        || inputs
            .workspace
            .recognizes_specifier_from(source, inputs.path)
        || selector_has_local_candidate(inputs.resolver, inputs.graph_files, source, inputs.path)
    {
        NodeId::module(source)
    } else {
        // External packages are outside this repository's export catalog.
        return;
    };
    push_selector_site(
        inputs,
        target.clone(),
        SelectorImportSite {
            line: line.max(1),
            specifier: source.to_owned(),
            reason,
        },
        sites,
    );
    edges.push((
        NodeId::file_in(inputs.interner, inputs.path),
        target,
        EdgeKind::SymbolImportUnknown,
    ));
}

fn selector_unknown_symbol(
    inputs: &ExportEdgeInputs<'_>,
    file: &Path,
    name: &str,
    site: SelectorImportSite,
    edges: &mut Vec<Edge>,
    sites: &mut SelectorImportSites,
) {
    // A known file with no concrete export (including ambiguous/default stars)
    // cannot be attached to an owning export, so preserve a global diagnostic.
    sites.unknown_symbol_targets.insert((
        FileNode::new(inputs.interner.intern_path(inputs.path)),
        FileNode::new(inputs.interner.intern_path(file)),
    ));
    let target = NodeId::module(format!("{}#{name}", file.display()));
    push_selector_site(inputs, target.clone(), site, sites);
    edges.push((
        NodeId::file_in(inputs.interner, inputs.path),
        target,
        EdgeKind::SymbolImportUnknown,
    ));
}

fn collect_reexport_selector_sites(
    inputs: &ExportEdgeInputs<'_>,
    edges: &mut Vec<Edge>,
    sites: &mut SelectorImportSites,
) {
    for export in &inputs.symbols.exports {
        if let ExportKind::ReExport { source, .. } = &export.kind {
            let load = WorkspaceLoadKind::from(export.import_kind());
            if selector_target(inputs, source, load).is_none() {
                selector_unknown(
                    inputs, source, export.line as usize, "unresolved re-export selector", load,
                    edges, sites,
                );
            }
        }
    }
}
