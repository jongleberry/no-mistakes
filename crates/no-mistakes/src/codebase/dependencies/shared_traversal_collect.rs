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
    if !(import_only && matches!(direction, Direction::Deps))
        || shared.has_missing_paths(args, cwd_early)
    {
        shared.ensure_facts()?;
    }
    let result = collect_and_filter_entries_prepared(args, direction, cwd_early, shared)?;
    let collected = shared
        .pending_lazy_facts
        .lock()
        .expect("lazy fact sink is poisoned")
        .take();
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
    let callable = has_callable_relationship(allowed.as_ref());
    validate_direction(&direction, &entrypoints, callable)?;
    validate_entrypoint_roots(&shared.root, &entrypoints, args)?;
    if matches!(direction, Direction::Dependents) && !callable {
        validate_native_roots(shared, &entrypoints, args.include_symbols)?;
    }
    let deleted_diagnostics =
        shared.reject_unknown_entrypoints(args, &entrypoints, allowed.as_ref(), cwd_early)?;

    let roots: Vec<NodeId> = entrypoints.iter().map(|e| e.node.clone()).collect();
    let ordinary_excluded = ordinary_exclusions(shared, &entrypoints);
    let import_only = !args.include_symbols && relationships_are_import_only(&args.relationships);
    let any_symbol = entrypoints.iter().any(|e| e.symbol.is_some());
    let allowed_key = traversal_relationship_key(allowed.as_ref());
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
    extend_scoped_seed_diagnostics(&mut runtime_diagnostics, shared.bounded_seed_diagnostics(args), &roots, &entries, allowed.as_ref(), args.depth);
    if import_only && matches!(direction, Direction::Deps) && shared.lazy_import_graph().is_some() {
        extend_scoped_seed_diagnostics(&mut runtime_diagnostics, shared.lazy_seed_diagnostics(), &roots, &entries, allowed.as_ref(), args.depth);
    }
    let use_symbols = args.include_symbols
        || (matches!(direction, Direction::Dependents) && entrypoints.iter().any(is_rust_item));
    let reached = (roots.as_slice(), entries.as_slice());
    let versions = version_diagnostics(&workspace, direction, allowed.as_ref(), reached);
    let native_gaps = native_gaps(use_symbols, shared, allowed.as_ref(), reached, direction)?;
    let unread_pages = markdown_traversal_diagnostics(
        shared,
        direction,
        args.depth,
        allowed.as_ref(),
        &entrypoints,
        &entries,
    );
    crate::invocation::check_timeout()?;
    let before = reached_before_filters(&entries);
    runtime_diagnostics.extend(import_source_diagnostics(
        args, shared, allowed.as_ref(), direction, &roots, &entries, &runtime_diagnostics,
    )?);
    runtime_diagnostics.extend(checkout_diagnostic(args, shared, allowed.as_ref(), direction, &roots));
    runtime_diagnostics.extend(shared.dataset.sources_for(&shared.root).auto_import_diagnostics(&shared.root));
    runtime_diagnostics.extend(build_output_skip_diagnostics(
        args, shared, allowed.as_ref(), direction, &roots, &entries,
    ));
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
    runtime_diagnostics.extend(playwright_project_diagnostics(shared, allowed.as_ref()));
    runtime_diagnostics.extend(native_gaps);
    runtime_diagnostics.extend(unread_pages);
    runtime_diagnostics.extend(versions);
    runtime_diagnostics.extend(swift_gaps(use_symbols, shared, allowed.as_ref())?);
    runtime_diagnostics.extend(graph_gap_diagnostics(
        use_symbols,
        shared,
        allowed.as_ref(),
        direction,
        &entrypoints,
        [&roots, &before],
        &entries,
    )?);
    runtime_diagnostics.extend(deleted_diagnostics);
    runtime_diagnostics.extend(frontend_diagnostics(shared, allowed.as_ref()));
    let build_plan = graph::GraphBuildPlan::from_allowed(allowed.as_ref());
    runtime_diagnostics.extend(configuration_diagnostics(shared, build_plan, &roots));
    let diagnostics =
        ordinary_report_diagnostics(shared, runtime_diagnostics, ordinary_excluded.as_ref());
    Ok(TraversalResult {
        entries,
        root: shared.root.clone(),
        diagnostics,
        tsconfig_provenance,
        projection: args.projection,
    })
}
