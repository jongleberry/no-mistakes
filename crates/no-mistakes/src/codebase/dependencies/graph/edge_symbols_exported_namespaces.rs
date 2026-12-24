/// The module of each exported namespace, also behind barrels that pass the
/// namespace on.
fn exported_namespaces<'a>(
    edges: &'a [Edge],
    facts: &dyn TsFactLookup,
    resolve: &impl Fn(&str, ImportKind, &Path) -> Option<(NodeId, EdgeKind)>,
) -> FxHashMap<&'a NodeId, &'a Path> {
    let mut namespaces: FxHashMap<&NodeId, &Path> = fx_map();
    for (from, to, _) in edges {
        let (NodeId::Symbol { file, symbol, .. }, NodeId::File(module)) = (from, to) else {
            continue;
        };
        // An export has edges to the file's side-effect imports and to modules
        // it loads as well, but reading it reads no export of those.
        let source = namespace_source(facts.get_ts_facts(file), symbol);
        let target = source.and_then(|(source, kind)| resolve(source, kind, file));
        if target.is_some_and(|(target, _)| target == *to) {
            namespaces.insert(from, module.as_ref());
        }
    }
    let mut known = 0;
    while known != namespaces.len() {
        known = namespaces.len();
        for (from, to, _) in edges {
            if let (NodeId::Symbol { file, symbol, .. }, Some(module)) =
                (from, namespaces.get(to).copied())
            {
                if !namespaces.contains_key(from) && passes_on(facts.get_ts_facts(file), symbol) {
                    namespaces.insert(from, module);
                }
            }
        }
    }
    namespaces
}

/// The import of `export * as ns`, or of an `import * as ns` that the file
/// exports again.
fn namespace_source<'a>(
    file: Option<&'a crate::codebase::ts_source::facts::TsFileFacts>,
    symbol: &str,
) -> Option<(&'a str, ImportKind)> {
    let symbols = file?.symbols.as_ref()?;
    let mut exports = symbols.exports.iter();
    exports.find_map(|export| match &export.kind {
        _ if export_symbol_name(export) != symbol => None,
        ExportKind::ReExport { source, imported } => {
            (imported == "*").then(|| (source.as_str(), export.import_kind()))
        }
        _ => {
            let local = export_local_name(export);
            let mut imports = symbols.imports.iter();
            let import = imports.find(|import| import.imported == "*" && import.local == local)?;
            Some((import.source.as_str(), import.import_kind()))
        }
    })
}

/// Whether the file declares nothing under this name: a re-export, an import
/// that is exported again, or a name behind `export *`.
fn passes_on(
    file: Option<&crate::codebase::ts_source::facts::TsFileFacts>,
    symbol: &str,
) -> bool {
    let symbols = file.and_then(|file| file.symbols.as_ref());
    symbols.is_some_and(|symbols| {
        let mut exports = symbols.exports.iter();
        exports.all(|export| {
            export_symbol_name(export) != symbol
                || matches!(export.kind, ExportKind::ReExport { .. })
                || {
                    let local = export_local_name(export);
                    symbols.imports.iter().any(|import| import.local == local)
                }
        })
    })
}

/// Connects a file or symbol that takes an exported namespace by name to every
/// export of the module. A symbol that is connected to one of them already
/// reads the namespace by member, so its answer is exact.
fn namespace_read_edges(
    edges: &[Edge],
    namespaces: &FxHashMap<&NodeId, &Path>,
    exports: &FxHashMap<&Path, Vec<(&NodeId, &str)>>,
) -> Vec<Edge> {
    let readers: Vec<_> = edges
        .iter()
        .filter_map(|(from, to, kind)| {
            let module = *namespaces.get(to)?;
            let (NodeId::Symbol { file: owner, .. }, reader) = (to, from) else {
                return None;
            };
            let own = matches!(reader, NodeId::File(file) if file == owner);
            (!own && !namespaces.contains_key(reader)).then_some((reader, module, *kind))
        })
        .collect();
    let nodes: FxHashSet<&NodeId> = readers.iter().map(|(reader, ..)| *reader).collect();
    let mut by_member: FxHashSet<(&NodeId, &Path)> = fx_set();
    // A file may import an export directly as well. That edge is certain and must
    // not be marked as a possible read.
    let mut certain: FxHashSet<(&NodeId, &NodeId, EdgeKind)> = fx_set();
    for (from, to, kind) in edges.iter().filter(|(from, ..)| nodes.contains(from)) {
        match (from, to) {
            (NodeId::Symbol { .. }, NodeId::Symbol { file, .. }) => {
                by_member.insert((from, file.as_ref()));
            }
            _ => {
                certain.insert((from, to, *kind));
            }
        }
    }
    let mut found = Vec::new();
    for (reader, module, kind) in readers {
        if by_member.contains(&(reader, module)) {
            continue;
        }
        for (symbol, _) in exports.get(module).into_iter().flatten() {
            if !certain.contains(&(reader, *symbol, kind)) {
                found.push((reader.clone(), (*symbol).clone(), kind));
            }
        }
    }
    found
}
