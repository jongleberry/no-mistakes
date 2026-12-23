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

/// Adds the files that load a target module in a way no call or reference
/// traces, such as `.then()` or a module passed on whole, and may read the
/// symbol from it.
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
        let reads = graph::untraced_module_reads(facts);
        let read = reads.iter().find(|read| {
            resolve_import_target(
                read.specifier,
                file,
                read.kind.into(),
                resolver,
                context.workspace,
                context.remapper,
            )
            .and_then(|target| target_symbols.get(&target))
            .is_some_and(|symbols| symbols.iter().any(|symbol| may_read(read, symbol)))
        });
        if let Some(read) = read {
            callers.push(CallerEntry {
                file: relative,
                symbol: None,
                depth: 1,
                via: vec![graph::reader_edge_kind(read.kind, false).as_str()],
            });
        }
    }
    callers
}

/// `symbol` is `ns.name` when the module re-exports the target as `ns`.
fn may_read(read: &crate::codebase::ts_source::module_facts::ModuleRead<'_>, symbol: &str) -> bool {
    let exported = symbol.split('.').next().unwrap_or(symbol);
    read.names
        .as_ref()
        .is_none_or(|names| names.contains(&exported))
}
