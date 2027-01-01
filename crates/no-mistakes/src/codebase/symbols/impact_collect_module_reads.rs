/// Whether `file` belongs on the requested side of the report. A test-like
/// name outside the configured tests belongs on neither.
fn caller_side(root: &Path, file: &Path, test_filter: &TestFileFilter, want_tests: bool) -> bool {
    let is_test = test_filter.is_match(root, file);
    is_test == want_tests && (is_test || !is_test_like_file(file))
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
            graph::resolve_module_reads(
                (&read.specifier, read.kind),
                file,
                resolver,
                context.workspace,
                context.visible_files,
            ).into_iter().flatten().find_map(|(target, kind)| {
            let symbols = target_symbols.get(&context.remapper.remap(&target)?)?;
            let used = symbols.iter().any(|symbol| may_read(read, symbol));
            used.then_some(kind)
            })
        }).or_else(|| jsdoc_read_caller_kind(facts, file, context, target_symbols, resolver));
        if let Some(kind) = kind {
            callers.push(CallerEntry {
                possible: false,
                file: relative,
                symbol: None,
                depth: 1,
                via: vec![kind.as_str()],
            });
        }
    }
    callers
}

fn jsdoc_read_caller_kind(
    facts: &crate::codebase::ts_source::facts::TsFileFacts,
    file: &Path,
    context: &LocalCallerContext<'_>,
    target_symbols: &BTreeMap<PathBuf, BTreeSet<String>>,
    resolver: &dyn crate::codebase::ts_resolver::ImportResolution,
) -> Option<crate::codebase::dependencies::EdgeKind> {
    use crate::codebase::dependencies::extract::ImportKind;
    use crate::codebase::dependencies::graph;
    if target_symbols.contains_key(file) {
        return None;
    }
    facts
        .jsdoc
        .symbol_imports
        .iter()
        .filter(|imp| imp.used_in_jsdoc)
        .find_map(|imp| {
            graph::resolve_module_reads(
                (&imp.source, ImportKind::Type),
                file,
                resolver,
                context.workspace,
                context.visible_files,
            )
            .into_iter()
            .flatten()
            .find_map(|(target, kind)| {
                let symbols = target_symbols.get(&context.remapper.remap(&target)?)?;
                symbols
                    .iter()
                    .any(|symbol| imp.matches_export(symbol))
                    .then_some(kind)
            })
        })
}

/// `symbol` is `ns.name` when the module re-exports the target as `ns`.
fn may_read(read: &crate::codebase::ts_source::module_facts::ModuleRead, symbol: &str) -> bool {
    let exported = symbol.split('.').next().unwrap_or(symbol);
    read.signature_names.as_ref().or(read.names.as_ref())
        .is_none_or(|names| names.iter().any(|name| name == exported))
}
