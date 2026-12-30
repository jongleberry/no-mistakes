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
/// It traces a namespace read by member already, but in a file without exports,
/// such as a test, only at the top level.
fn untraced_module_reads(
    file: &crate::codebase::ts_source::facts::TsFileFacts,
) -> impl Iterator<Item = &ModuleRead> {
    let symbols = file.symbols.as_ref();
    let no_exports = symbols.is_some_and(|symbols| symbols.exports.is_empty());
    symbol_module_reads(file)
        .filter(move |read| no_exports || read.names.is_none() || read.namespace.is_none())
}

impl DepGraph {
    /// Whether the edge only says that a load or a namespace may read the symbol.
    pub(crate) fn is_module_read_edge(&self, from: &NodeId, to: &NodeId, kind: EdgeKind) -> bool {
        matches!(to, NodeId::Symbol { .. })
            && self
                .selector_import_sites
                .module_read_edges
                .contains(&(from.clone(), to.clone(), kind))
    }
}

/// Connects the importing file to each symbol such a load may read, unless one
/// of its symbols is connected to it already.
fn collect_module_read_edges(
    files: &[PathBuf],
    edges: &[Edge],
    members: &NamespaceMembers,
    facts: &dyn TsFactLookup,
    jsdoc_imports: bool,
    resolve: impl Fn(&str, ImportKind, &Path) -> Option<(NodeId, EdgeKind)> + Sync,
) -> Vec<Edge> {
    let reads: Vec<_> = files
        .par_iter()
        .flat_map_iter(|path| {
            let file = facts.get_ts_facts(path);
            let reads = file.into_iter().flat_map(untraced_module_reads)
                .map(|read| (read.specifier.as_str(), read.kind, Some(read)));
            let whole = file.filter(|_| jsdoc_imports).into_iter()
                .flat_map(|file| &file.jsdoc.symbol_imports)
                .filter(|import| import.imported == "*" && import.members.is_none())
                .map(|import| (import.source.as_str(), ImportKind::Type, None));
            reads.chain(whole).filter_map(|(source, kind, read)| {
                let (target, kind) = resolve(source, kind, path)?;
                let target = target.as_file().filter(|target| {
                    is_indexable(target) || crate::codebase::ts_source::is_component(target)
                })?;
                Some((path.as_path(), Arc::<Path>::from(target), kind, read))
            })
        })
        .collect();
    let importers: FxHashSet<&Path> = reads.iter().map(|(path, ..)| *path).collect();
    let mut exports: FxHashMap<&Path, Vec<(&NodeId, &str)>> = fx_map();
    let namespaces = exported_namespaces(edges, facts, &resolve);
    let mut traced: FxHashSet<(&Path, &NodeId)> = fx_set();
    let idle = reads.is_empty() && namespaces.is_empty();
    for (from, to, _) in edges.iter().filter(|_| !idle) {
        match (from, to) {
            (NodeId::File(from), NodeId::Symbol { file, symbol, .. }) if from == file => {
                let owner = exports.entry(file.as_ref()).or_default();
                owner.push((to, symbol.as_ref()));
            }
            _ => {
                let importer = from.as_file().filter(|file| importers.contains(file));
                traced.extend(importer.map(|importer| (importer, to)));
            }
        }
    }
    let exports = ModuleExports {
        names: exports,
        namespaces,
    };
    let mut found = namespace_read_edges(edges, &exports, members);
    for (path, target, kind, read) in &reads {
        let names = read.and_then(|read| read_members(path, target, read, &exports, members));
        let names = names.as_ref();
        let names = names.map(|names| names.iter().map(String::as_str).collect());
        for symbol in exports.read(target, names) {
            if !traced.contains(&(*path, symbol)) {
                found.push((NodeId::file(path), symbol.clone(), *kind));
            }
        }
    }
    found.sort();
    found.dedup();
    found
}

/// The names of the read. `import * as barrel` also tells what is read from a
/// namespace that the barrel exports: `pricing.price` instead of `pricing`.
fn read_members(
    path: &Path,
    target: &Path,
    read: &ModuleRead,
    exports: &ModuleExports<'_>,
    members: &NamespaceMembers,
) -> Option<Vec<String>> {
    let names = read.names.clone()?;
    if read.namespace.is_none() {
        return Some(names);
    }
    let nested = |name: &String| {
        let mut symbols = exports.names.get(target)?.iter();
        let (symbol, _) = symbols.find(|(_, export)| export == name)?;
        members
            .get(&(NodeId::file(path), (*symbol).clone()))?
            .as_ref()
    };
    let names = names.into_iter().flat_map(|name| match nested(&name) {
        Some(members) => members.iter().map(|m| format!("{name}.{m}")).collect(),
        None => vec![name],
    });
    Some(names.collect())
}
