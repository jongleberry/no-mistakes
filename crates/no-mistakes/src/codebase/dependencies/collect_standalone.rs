pub(crate) fn collect_and_filter_entries(
    args: &TraverseArgs,
    direction: Direction,
    cwd_early: &Path,
    timings: &mut crate::codebase::timing::PhaseTimings,
) -> Result<TraversalResult> {
    collect_with_context(args, direction, cwd_early, timings).map(|(result, _)| result)
}

fn collect_with_context(
    args: &TraverseArgs,
    direction: Direction,
    cwd_early: &Path,
    timings: &mut crate::codebase::timing::PhaseTimings,
) -> Result<(TraversalResult, SharedTraversalContext)> {
    let _setup_paths = crate::integration_tests::test_config::vitest::setup_resolution::SetupPathDemand::enter(false);
    let root = resolve_root(args, cwd_early);
    let root = crate::codebase::ts_resolver::normalize_path(&root);
    let allowed = relationship_filter(&args.relationships);
    let build_plan = graph::GraphBuildPlan::from_allowed(allowed.as_ref())
        .with_import_roles(true)
        .with_symbols(traversal_needs_symbol_facts(args));
    let mut framework_plan =
        crate::codebase::testing_analysis::plan::FrameworkPreparationPlan::for_graph(build_plan);
    framework_plan.include_framework_names(args.tests.iter().map(String::as_str));
    let shared = SharedTraversalContext::prepare_with_framework_plan_for_direction(
        root,
        args.tsconfig.as_deref(),
        None,
        build_plan,
        framework_plan,
        direction,
    );
    let mut shared = shared?;
    // This private traversal owns its session and answers only this command.
    shared
        .dataset
        .sources_for(&shared.root)
        .declare_no_rust_item_queries();
    validate_candidate_bounds(args, direction)?;
    if args.has_candidate_bounds() {
        shared.apply_candidate_inventory(args)?;
    }

    timings.mark("search");
    timings.mark("ingest");
    let result = collect_and_filter_entries_shared(args, direction, cwd_early, &mut shared)?;
    timings.mark("parse");
    timings.mark("analysis");
    Ok((result, shared))
}
