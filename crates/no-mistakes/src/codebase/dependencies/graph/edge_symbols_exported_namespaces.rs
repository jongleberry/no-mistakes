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
        _ if !is_exported_as(export, symbol) => None,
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
            !is_exported_as(export, symbol)
                || matches!(export.kind, ExportKind::ReExport { .. })
                || !export.separate_from_type_import(symbols) && {
                    let local = export_local_name(export);
                    symbols.imports.iter().any(|import| import.local == local)
                }
        })
    })
}

fn is_exported_as(export: &crate::codebase::ts_symbols::Export, symbol: &str) -> bool {
    match export.kind {
        ExportKind::Default => symbol == "default",
        _ => export.name == symbol,
    }
}

/// The exports of each module, and the ones that are a namespace of a module.
struct ModuleExports<'a> {
    names: FxHashMap<&'a Path, Vec<(&'a NodeId, &'a str)>>,
    namespaces: FxHashMap<&'a NodeId, &'a Path>,
}

impl<'a> ModuleExports<'a> {
    /// What a read of `members` of the module reaches, also in the namespaces
    /// it exports. `None` reads the module whole.
    fn read(&self, module: &'a Path, members: Option<Vec<&str>>) -> Vec<&'a NodeId> {
        let mut found = Vec::new();
        let mut whole: FxHashSet<&Path> = fx_set();
        let mut pending = vec![(module, members)];
        while let Some((module, members)) = pending.pop() {
            if members.is_none() && !whole.insert(module) {
                continue;
            }
            for (symbol, name) in self.names.get(module).into_iter().flatten() {
                let rest = members.as_ref().map(|members| {
                    let rests = members.iter().filter_map(|member| after_name(member, name));
                    rests.collect::<Vec<_>>()
                });
                if rest.as_ref().is_some_and(Vec::is_empty) {
                    continue;
                }
                found.push(*symbol);
                if let Some(inner) = self.namespaces.get(symbol) {
                    // One use of the inner namespace on its own reads it whole.
                    let rest = rest.and_then(|rest| rest.into_iter().collect());
                    pending.push((inner, rest));
                }
            }
        }
        found
    }
}

/// The part of `member` behind the export `name`: `Some(None)` for the export
/// itself, and `None` for another export.
fn after_name<'m>(member: &'m str, name: &str) -> Option<Option<&'m str>> {
    match member.strip_prefix(name)? {
        "" => Some(None),
        rest => rest.strip_prefix('.').map(Some),
    }
}

/// Connects a file or symbol that takes an exported namespace by name to the
/// members it reads, or to every export when it uses the namespace whole.
fn namespace_read_edges(
    edges: &[Edge],
    exports: &ModuleExports<'_>,
    members: &NamespaceMembers,
) -> Vec<Edge> {
    let readers: Vec<_> = edges
        .iter()
        .filter_map(|(from, to, kind)| {
            let module = *exports.namespaces.get(to)?;
            let own = from.as_file().is_some() && from.as_file() == symbol_file(to);
            (!own && !exports.namespaces.contains_key(from)).then_some((from, to, module, *kind))
        })
        .collect();
    let nodes: FxHashSet<&NodeId> = readers.iter().map(|(reader, ..)| *reader).collect();
    // A reader may import an export directly as well, or be connected to a member
    // already. Such an edge is certain and must not be marked as a possible read.
    let certain: FxHashSet<(&NodeId, &NodeId, EdgeKind)> = edges
        .iter()
        .filter(|(from, ..)| nodes.contains(from))
        .map(|(from, to, kind)| (from, to, *kind))
        .collect();
    let mut found = Vec::new();
    let mut follow = |reader: &NodeId, module, members: Option<&BTreeSet<String>>, kind| {
        let members = members.map(|members| members.iter().map(String::as_str).collect());
        let read = exports.read(module, members);
        let possible = read.iter().filter(|to| !certain.contains(&(reader, *to, kind)));
        found.extend(possible.map(|to| (reader.clone(), (*to).clone(), kind)));
        read
    };
    let mut reached: FxHashSet<(&NodeId, &NodeId)> = fx_set();
    let mut unknown = Vec::new();
    for (reader, namespace, module, kind) in readers {
        match members.get(&(reader.clone(), namespace.clone())) {
            Some(members) => {
                let read = follow(reader, module, members.as_ref(), kind);
                reached.extend(read.into_iter().map(|symbol| (reader, symbol)));
            }
            None => unknown.push((reader, namespace, module, kind)),
        }
    }
    // `outer.inner.price` has an edge to `inner` as well, which is no other use.
    unknown.retain(|(reader, namespace, ..)| !reached.contains(&(*reader, *namespace)));
    for (reader, _, module, kind) in unknown {
        follow(reader, module, None, kind);
    }
    found
}

fn symbol_file(node: &NodeId) -> Option<&Path> {
    match node {
        NodeId::Symbol { file, .. } => Some(file.as_ref()),
        _ => None,
    }
}
