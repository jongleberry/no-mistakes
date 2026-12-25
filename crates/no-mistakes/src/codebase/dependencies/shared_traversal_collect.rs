pub fn collect_and_filter_entries_shared(
    args: &TraverseArgs,
    direction: Direction,
    cwd_early: &Path,
    shared: &mut SharedTraversalContext,
) -> Result<TraversalResult> {
    let explicit_roots = explicit_existing_entry_files(args, &shared.root, cwd_early);
    shared.add_explicit_roots(&explicit_roots);
    validate_candidate_bounds(args, direction)?;
    let import_only = !args.include_symbols && relationships_are_import_only(&args.relationships);
    if !(import_only && matches!(direction, Direction::Deps)) || shared.has_missing_paths(args, cwd_early) {
        shared.ensure_facts();
    }
    let result = collect_and_filter_entries_prepared(args, direction, cwd_early, shared)?;
    let collected = shared.pending_lazy_facts.lock().expect("lazy fact sink is poisoned").take();
    if let Some(collected) = collected {
        shared.extend_lazy_facts(collected);
    }
    shared.graph_builds = shared.graph_cache.build_count();
    shared.symbol_index_builds = shared.symbol_index_cache.build_count();
    Ok(result)
}

pub fn collect_and_filter_entries_prepared(
    args: &TraverseArgs,
    direction: Direction,
    cwd_early: &Path,
    shared: &SharedTraversalContext,
) -> Result<TraversalResult> {
    validate_candidate_bounds(args, direction)?;
    shared.session.record_work("traversal.requests", 1);
    let workspace = shared.dataset.workspace();
    let overlay = args
        .has_candidate_bounds()
        .then(|| shared.snapshot_resolution_visible(&shared.graph_files));
    let entrypoints = resolve_entrypoints_with_files_and_workspace(EntrypointResolution {
        raw_entrypoints: &args.files,
        symbol_entrypoints: &args.file_symbols,
        structured_entrypoints: &args.file_entrypoints_are_structured,
        root: &shared.root,
        cwd: cwd_early,
        graph_files: &shared.graph_files,
        visible_lookup: overlay
            .as_ref()
            .map(|lookup| lookup as &dyn crate::codebase::ts_resolver::VisiblePathLookup),
        include_symbols: args.include_symbols,
        workspace: &workspace,
        interner: shared.session.interner(),
    });
    let allowed = relationship_filter(&args.relationships);
    validate_direction(
        &direction,
        &entrypoints,
        has_callable_relationship(allowed.as_ref()),
    )?;
    let deleted_diagnostics =
        shared.reject_unknown_entrypoints(args, &entrypoints, allowed.as_ref(), cwd_early)?;

    let roots: Vec<NodeId> = entrypoints
        .iter()
        .map(|entrypoint| entrypoint.node.clone())
        .collect();
    let ordinary_excluded = ordinary_exclusions(shared, &entrypoints);
    let import_only = !args.include_symbols && relationships_are_import_only(&args.relationships);
    let any_symbol = entrypoints
        .iter()
        .any(|entrypoint| entrypoint.symbol.is_some());
    let mut allowed_key = allowed
        .iter()
        .flat_map(|allowed| allowed.iter().copied())
        .collect::<Vec<_>>();
    allowed_key.sort();
    let traversal_key = TraversalCacheKey {
        generation: shared.analysis_generation,
        dependents: matches!(direction, Direction::Dependents),
        entrypoints: entrypoints
            .iter()
            .map(|entrypoint| {
                (
                    entrypoint.file.clone(),
                    entrypoint.node.clone(),
                    entrypoint.symbol.clone(),
                )
            })
            .collect(),
        depth: args.depth,
        allowed: allowed_key,
        include_symbols: args.include_symbols,
        import_only,
        tests: args.tests.clone(),
        candidate_include: args.candidate_include.clone(),
        candidate_exclude: args.candidate_exclude.clone(),
    };
    let (entries, mut runtime_diagnostics, tsconfig_provenance) =
        cached_traversal_entries(shared, traversal_key, || {
            let symbol_index = if matches!(direction, Direction::Dependents)
                && any_symbol
                && !args.include_symbols
            {
                Some(shared.symbol_index_shared()?)
            } else {
                None
            };
            let entries = collect_uncached_entries(
                UncachedTraversalRequest {
                    args,
                    direction,
                    entrypoints: &entrypoints,
                    roots: &roots,
                    allowed: allowed.as_ref(),
                    import_only,
                    any_symbol,
                    symbol_index: symbol_index.as_deref(),
                },
                shared,
            )?;
            record_tsconfig_problems(shared, args, direction, &entrypoints, &entries);
            let tsconfig_provenance = entrypoints
                .iter()
                .filter_map(|entrypoint| entrypoint.node.as_file())
                .map(|file| shared.tsconfig_catalog.provenance_for(file))
                .map(|mut provenance| {
                    provenance.importer = provenance
                        .importer
                        .strip_prefix(&shared.root)
                        .unwrap_or(&provenance.importer)
                        .to_path_buf();
                    provenance.config = provenance
                        .config
                        .map(|config| visible_provenance_path(shared, config));
                    provenance
                })
                .collect();
            Ok((entries, tsconfig_provenance))
        })?;
    extend_scoped_seed_diagnostics(
        &mut runtime_diagnostics,
        shared.bounded_seed_diagnostics(args),
        &entries,
    );
    crate::invocation::check_timeout()?;
    let reached = reached_before_filters(direction, &entries);
    let entries = apply_filters(
        entries,
        args,
        &shared.root,
        &shared.config,
        &shared.tsconfig,
        shared.dataset.visible_paths(),
        shared.prepared_test_projects.as_deref(),
    )?;
    shared
        .session
        .record_work("traversal.nodes", entries.len() as u64);
    if allowed.as_ref().is_some_and(|kinds| kinds.contains(&EdgeKind::RouteTest) || kinds.contains(&EdgeKind::Selector)) {
        runtime_diagnostics.extend(shared.prepared_graph.unresolved_projects().iter().map(|issue| {
            crate::codebase::ts_resolver::TsConfigDiagnostic::config(
                crate::codebase::ts_resolver::TsConfigDiagnosticKind::UnresolvedPlaywrightProjects,
                &issue.path,
                issue.graph_detail(),
            )
        }));
    }
    if !shared.config.tests.go.modules.is_empty()
        && allowed.as_ref().is_none_or(|kinds| kinds.contains(&EdgeKind::GoImplements))
    {
        let graph = report_graph(args, shared, allowed.as_ref())?;
        let mut gaps = graph.parse_errors()
            .filter(|(path, _)| path.extension().is_some_and(|ext| ext == "go"))
            .collect::<Vec<_>>();
        gaps.extend(graph.go.interface_gaps.iter().map(|(path, detail)| (path.as_path(), detail.as_str())));
        gaps.sort_unstable();
        runtime_diagnostics.extend(gaps.into_iter().map(|(path, detail)| {
            crate::codebase::ts_resolver::TsConfigDiagnostic {
                kind: crate::codebase::ts_resolver::TsConfigDiagnosticKind::UnanalyzableGoSource,
                config: None,
                file: Some(path.to_path_buf()),
                detail: detail.to_owned(),
                candidates: Vec::new(),
            }
        }));
    }
    if allowed.as_ref().is_none_or(|kinds| kinds.contains(&EdgeKind::ProcessSpawn)) {
        let graph = report_graph(args, shared, allowed.as_ref())?;
        runtime_diagnostics.extend(launch_folder_diagnostics(&graph, direction, [&roots, &reached], &entries));
    }
    if graph::GraphBuildPlan::from_allowed(allowed.as_ref()).needs_dotnet_facts() {
        runtime_diagnostics.extend(dotnet_traversal_diagnostics(shared));
    }
    runtime_diagnostics.extend(deleted_diagnostics);
    let diagnostics = ordinary_report_diagnostics(shared, runtime_diagnostics, ordinary_excluded.as_ref());
    Ok(TraversalResult {
        entries,
        root: shared.root.clone(),
        diagnostics,
        tsconfig_provenance,
        projection: args.projection,
    })
}
