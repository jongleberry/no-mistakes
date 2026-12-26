/// Whether `file` belongs on the requested side of the report. A test-like
/// name outside the configured tests belongs on neither.
fn caller_side(root: &Path, file: &Path, test_filter: &TestFileFilter, want_tests: bool) -> bool {
    let is_test = test_filter.is_match(root, file);
    is_test == want_tests && (is_test || !is_test_like_file(file))
}

fn resolve_import_target(
    source: &str,
    file: &Path,
    kind: crate::codebase::workspace_resolution::WorkspaceLoadKind,
    resolver: &dyn crate::codebase::ts_resolver::ImportResolution,
    workspace: &crate::codebase::workspace_resolution::WorkspaceMap,
    remapper: &crate::codebase::ts_source::FrozenPathRemapper,
) -> Option<PathBuf> {
    let target = resolver.resolve(source, file).or_else(|| {
        workspace.resolve_from_with_conditions(
            source,
            file,
            Some(resolver.visible_files()?),
            kind,
            resolver.custom_conditions(file),
        )
    })?;
    remapper.remap(&target)
}

/// Adds the files that load a target module and may read the symbol from it in a
/// way no call or reference traces: `.then()`, a module passed on whole, or
/// `ns.name` outside any function.
fn with_module_read_callers(
    mut callers: Vec<CallerEntry>,
    context: &LocalCallerContext<'_>,
    target_symbols: &BTreeMap<PathBuf, BTreeSet<String>>,
    root: &Path,
    resolver: &dyn crate::codebase::ts_resolver::ImportResolution,
    wanted: impl Fn(&Path) -> bool,
) -> Vec<CallerEntry> {
    use crate::codebase::dependencies::graph;
    let known: BTreeSet<String> = callers.iter().map(|caller| caller.file.clone()).collect();
    for (file, facts) in context.facts {
        let relative = relative_slash_path(root, file);
        if known.contains(&relative) || !wanted(file) {
            continue;
        }
        let mut reads = graph::symbol_module_reads(facts).filter(|read| !read.unused_namespace);
        let kind = reads.find_map(|read| {
            // The report lists a file that exports the symbol again as an export.
            if read.namespace.is_some() && read.names.is_some() && target_symbols.contains_key(file)
            {
                return None;
            }
            let (target, kind) = graph::resolve_module_read(
                (&read.specifier, read.kind),
                file,
                resolver,
                context.workspace,
                context.visible_files,
            )?;
            let symbols = target_symbols.get(&context.remapper.remap(&target)?)?;
            let used = symbols.iter().any(|symbol| may_read(read, symbol));
            used.then_some(kind)
        });
        if let Some(kind) = kind {
            callers.push(CallerEntry {
                file: relative,
                symbol: None,
                depth: 1,
                via: vec![kind.as_str()],
            });
        }
    }
    callers
}

/// `symbol` is `ns.name` when the module re-exports the target as `ns`.
fn may_read(read: &crate::codebase::ts_source::module_facts::ModuleRead, symbol: &str) -> bool {
    let exported = symbol.split('.').next().unwrap_or(symbol);
    read.names
        .as_ref()
        .is_none_or(|names| names.iter().any(|name| name == exported))
}
