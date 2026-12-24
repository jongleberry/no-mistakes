/// Whole-module loads that may read an export. A namespace that is only
/// exported again is left out: it is followed as a barrel.
pub(crate) fn symbol_module_reads(
    file: &crate::codebase::ts_source::facts::TsFileFacts,
) -> impl Iterator<Item = &ModuleRead> {
    let exports = file.symbols.iter().flat_map(|symbols| &symbols.exports);
    let exported: FxHashSet<String> = match file.module_reads.is_empty() {
        true => fx_set(),
        false => exports.map(export_local_name).collect(),
    };
    let mut reads = file.module_reads.iter();
    std::iter::from_fn(move || {
        reads.find(|read| match (&read.names, &read.namespace) {
            (Some(names), _) => !names.is_empty(),
            (None, Some(local)) => !exported.contains(local),
            (None, None) => true,
        })
    })
}

/// Loads whose reads the per-symbol walk cannot trace to a call or reference:
/// `import()`, `require()`, `import("x")` types and a namespace passed on whole.
/// It traces a namespace read by member already.
fn untraced_module_reads(
    file: &crate::codebase::ts_source::facts::TsFileFacts,
) -> impl Iterator<Item = &ModuleRead> {
    symbol_module_reads(file).filter(|read| read.names.is_none() || read.namespace.is_none())
}

impl DepGraph {
    /// Whether the edge only says that a whole-module load may read the symbol.
    pub(crate) fn is_module_read_edge(&self, from: &NodeId, to: &NodeId, kind: EdgeKind) -> bool {
        matches!((from, to), (NodeId::File(_), NodeId::Symbol { .. }))
            && self
                .selector_import_sites
                .module_read_edges
                .contains(&(from.clone(), to.clone(), kind))
    }
}

/// Whether `symbol` is a namespace: `export * as ns`, or an `import * as ns`
/// that the file exports again. An exported function that loads a module has an
/// edge to the module as well, but reading the function reads no export of it.
fn exports_namespace(
    file: Option<&crate::codebase::ts_source::facts::TsFileFacts>,
    symbol: &str,
) -> bool {
    let Some(symbols) = file.and_then(|file| file.symbols.as_ref()) else {
        return false;
    };
    let mut exports = symbols.exports.iter();
    exports.any(|export| {
        export_symbol_name(export) == symbol
            && match &export.kind {
                ExportKind::ReExport { imported, .. } => imported == "*",
                _ => {
                    let local = export_local_name(export);
                    let mut imports = symbols.imports.iter();
                    imports.any(|import| import.imported == "*" && import.local == local)
                }
            }
    })
}

/// Connects the importing file to each symbol such a load may read, unless one
/// of its symbols is connected to it already.
fn collect_module_read_edges(
    files: &[PathBuf],
    edges: &[Edge],
    facts: &dyn TsFactLookup,
    resolve: impl Fn(&str, ImportKind, &Path) -> Option<(NodeId, EdgeKind)> + Sync,
) -> Vec<Edge> {
    let reads: Vec<_> = files
        .par_iter()
        .flat_map_iter(|path| {
            let reads = facts.get_ts_facts(path).map(untraced_module_reads);
            reads.into_iter().flatten().filter_map(|read| {
                let (target, kind) = resolve(&read.specifier, read.kind, path)?;
                let target = target.as_file().filter(|target| is_indexable(target))?;
                Some((path.as_path(), Arc::<Path>::from(target), kind, read.names.as_ref()))
            })
        })
        .collect();
    let importers: FxHashSet<&Path> = reads.iter().map(|(path, ..)| *path).collect();
    let mut exports: FxHashMap<&Path, Vec<(&NodeId, &str)>> = fx_map();
    let mut namespaces: FxHashMap<&NodeId, &Path> = fx_map();
    let mut traced: FxHashSet<(&Path, &NodeId)> = fx_set();
    for (from, to, _) in edges.iter().filter(|_| !reads.is_empty()) {
        match (from, to) {
            (NodeId::File(from), NodeId::Symbol { file, symbol, .. }) if from == file => {
                let owner = exports.entry(file.as_ref()).or_default();
                owner.push((to, symbol.as_ref()));
            }
            // Reading an exported namespace may read any export of the module.
            (NodeId::Symbol { file, symbol, .. }, NodeId::File(module)) => {
                if exports_namespace(facts.get_ts_facts(file), symbol) {
                    namespaces.insert(from, module.as_ref());
                }
            }
            _ => {
                let importer = from.as_file().filter(|file| importers.contains(file));
                traced.extend(importer.map(|importer| (importer, to)));
            }
        }
    }
    let mut found = Vec::new();
    for (path, target, kind, names) in &reads {
        let mut modules = vec![(target.as_ref(), *names)];
        let mut visited: FxHashSet<&Path> = fx_set();
        while let Some((module, names)) = modules.pop() {
            for (symbol, name) in exports.get(module).into_iter().flatten() {
                if names.is_some_and(|names| !names.iter().any(|read| read == name)) {
                    continue;
                }
                if !traced.contains(&(*path, *symbol)) {
                    found.push((NodeId::file(path), (*symbol).clone(), *kind));
                }
                if let Some(module) = namespaces.get(symbol) {
                    if visited.insert(module) {
                        modules.push((module, None));
                    }
                }
            }
        }
    }
    found.sort();
    found.dedup();
    found
}
