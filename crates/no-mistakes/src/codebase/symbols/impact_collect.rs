include!("impact_collect_entry.rs");

struct PreparedReportContext<'a> {
    args: &'a SymbolsArgs,
    root: &'a Path,
    tsconfig_catalog: &'a crate::codebase::ts_resolver::TsConfigCatalog,
    session: &'a crate::codebase::analysis_session::AnalysisSession,
    graph_files: &'a GraphFiles,
    test_filter: &'a TestFileFilter,
    workspace: &'a crate::codebase::workspace_resolution::IndexedWorkspaceMap,
    graph: &'a DepGraph,
    facts: &'a TsFactMap,
}

fn build_report_from_prepared(
    context: &PreparedReportContext<'_>,
    target_file: &Path,
    symbol: &str,
) -> Result<SignatureImpactReport> {
    let PreparedReportContext {
        args,
        root,
        tsconfig_catalog,
        session,
        graph_files,
        test_filter,
        workspace,
        graph,
        facts,
    } = context;
    ensure_signature_impact_target_analyzed(context, target_file)?;
    let remapper = crate::codebase::ts_source::FrozenPathRemapper::from_paths(
        graph_files.iter_visible().cloned(),
    );
    let visible_files = graph_files;
    let interner = session.interner();
    let target = NodeId::symbol_in(interner, target_file, symbol);
    let definition =
        if let Some(location) = export_location(facts, target_file, root, symbol, false)? {
            location
        } else if graph.dependencies_of_node(&target).is_some()
            || graph.dependents_of_node(&target).is_some()
        {
            let Some(location) = export_location(facts, target_file, root, symbol, true)? else {
                bail!(
                    "`{}` is not exported by `{}`",
                    symbol,
                    args.files[0].display()
                );
            };
            location
        } else {
            bail!(
                "`{}` is not exported by `{}`",
                symbol,
                args.files[0].display()
            );
        };
    // Caller names are resolved separately from graph traversal. Keep the
    // same bounded probes when identifying the local binding of an export.
    let ordinary = session.normalized_visible(&visible_files);
    let lookup: std::sync::Arc<dyn crate::codebase::ts_resolver::VisiblePathLookup> =
        match graph_files.import_links() {
            Some(inputs) => inputs.resolver_scope(ordinary),
            None => ordinary,
        };
    let resolver = crate::codebase::ts_resolver::ScopedImportResolver::new_in_session_with_prepared(
        tsconfig_catalog, lookup, *session,
    );
    let imports = SplitImports { context, resolver: &resolver, remapper: &remapper };
    let mut split_paths = BTreeSet::new();
    let (exports, export_nodes, targets) =
        export_paths(&imports, target_file, root, &definition, interner, &mut split_paths);
    let mut unanalyzed = signature_impact_unanalyzed(context, target_file, &exports)?;
    // Callers can depend on the imported type via parameters or an inferred
    // return. Use the same traversal as for any other function.
    note_uncertain_readers(&imports, &split_paths, &mut unanalyzed);
    let mut entries = graph.dependents_of_symbol_nodes(&targets, None, Some(&signature_impact_edges()));
    let target_symbols =
        signature_target_symbols(target_file, symbol, &export_nodes, &visible_files, facts);
    let file_entry_target_symbols = add_file_imports(
        context, &export_nodes, target_file, &target_symbols, &mut entries,
    );
    let local_caller_context =
        prepare_local_caller_context(facts, workspace, &visible_files, &remapper);
    let mut affected_imports = BTreeSet::new();
    let production_extra_callers = local_caller_entries(
        &local_caller_context,
        &target_symbols,
        root,
        &resolver,
        test_filter,
        false,
        &mut affected_imports,
    );
    let test_extra_callers = local_caller_entries(
        &local_caller_context,
        &target_symbols,
        root,
        &resolver,
        test_filter,
        true,
        &mut affected_imports,
    );
    let suggested_entries = suggested_test_entries(
        graph,
        &entries,
        &production_extra_callers,
        root,
        &file_entry_target_symbols,
        facts,
        interner,
    );
    let suggested_tests = suggested_tests(
        &suggested_entries,
        root,
        test_filter,
        &test_extra_callers,
        &file_entry_target_symbols,
        facts,
    );
    let caller_context = CallerEntriesContext {
        root,
        test_filter,
        export_nodes: &export_nodes,
        file_target_symbols: &file_entry_target_symbols,
        facts,
    };

    let production_callers = caller_entries(&entries, &caller_context, false, &production_extra_callers);
    let test_callers = caller_entries(&entries, &caller_context, true, &test_extra_callers);
    for caller in production_callers.iter().chain(&test_callers) {
        affected_imports.remove(&caller.file);
    }
    Ok(SignatureImpactReport {
        selection: Default::default(),
        roots: vec![format!("{}#{}", args.files[0].display(), symbol)],
        symbol: symbol.to_string(),
        definition,
        production_callers,
        test_callers,
        affected_imports,
        warnings: signature_impact_warnings(&suggested_tests, &unanalyzed),
        unanalyzed,
        exports,
        suggested_tests,
    })
}

include!("impact_collect_failures.rs");

/// Shared inputs for both caller passes.
struct LocalCallerContext<'a> {
    facts: &'a TsFactMap,
    workspace: &'a crate::codebase::workspace_resolution::IndexedWorkspaceMap,
    visible_files: &'a dyn crate::codebase::ts_resolver::VisiblePathLookup,
    remapper: &'a crate::codebase::ts_source::FrozenPathRemapper,
}

/// Borrow prepared inputs so neither pass rediscovers files or parses sources.
fn prepare_local_caller_context<'a>(
    facts: &'a TsFactMap,
    workspace: &'a crate::codebase::workspace_resolution::IndexedWorkspaceMap,
    visible_files: &'a dyn crate::codebase::ts_resolver::VisiblePathLookup,
    remapper: &'a crate::codebase::ts_source::FrozenPathRemapper,
) -> LocalCallerContext<'a> {
    LocalCallerContext {
        facts,
        workspace,
        visible_files,
        remapper,
    }
}

include!("impact_collect_exports.rs");

#[cfg(all(test, any(nm_shard_all, nm_shard_1)))]
mod impact_collect_caller_context_tests;
#[cfg(all(test, any(nm_shard_all, nm_shard_2)))]
mod impact_collect_caller_tests;
#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
mod impact_collect_failure_tests;
#[cfg(all(test, any(nm_shard_all, nm_shard_1)))]
mod impact_collect_tests;
