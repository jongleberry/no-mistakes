pub fn collect_report(args: &SymbolsArgs) -> Result<SignatureImpactReport> {
    if args.files.len() != 1 {
        bail!("signature-impact mode requires exactly one file");
    }
    let Some(symbol) = args.symbol.as_deref().filter(|value| !value.is_empty()) else {
        bail!("signature-impact mode requires --symbol <SYMBOL>");
    };

    let cwd = std::env::current_dir().context("reading current directory")?;
    let root = resolve_root(args.root.as_deref(), &cwd);
    let root = crate::codebase::ts_resolver::normalize_path(&root);
    let session = crate::codebase::analysis_session::AnalysisSession::new(
        crate::diagnostics::current(),
    );
    let visible_paths = session.visible_paths(&root);
    let root_visible_paths = visible_paths.paths_for(&root);
    let tsconfig = session.tsconfig(&root, args.tsconfig.as_deref())?;
    let target_file = signature_target(args, &root, &cwd)?;
    let mut graph_file_paths = root_visible_paths.as_ref().clone();
    if target_file.is_file() && !graph_file_paths.contains(&target_file) {
        graph_file_paths.push(target_file.clone());
    }
    let mut graph_files = GraphFiles::from_files(graph_file_paths);
    let config = session.config(&root, args.config.as_deref())?;
    let graph_plan = signature_impact_graph_plan();
    let codebase_config =
        crate::codebase::config::config_from_loaded_v2(&root, args.config.as_deref(), &config);
    let dataset = session.dataset(&root);
    let sources = dataset.sources_for(&root);
    graph_files.query_imports = crate::codebase::dependencies::graph::LinkedInputs::prepare(
        &sources,
        &root,
        &config.filesystem.skip_directories,
        None,
    );
    let workspace = dataset.workspace();
    let framework_plan = crate::codebase::testing_analysis::plan::FrameworkPreparationPlan::for_graph(
        graph_plan,
    );
    let (tsconfig_catalog, prepared_test_projects) =
        crate::codebase::dependencies::prepare_tsconfig_catalog_with_framework_projects(
            crate::codebase::dependencies::FrameworkCatalogPreparation {
                root: &root,
                tsconfig_path: args.tsconfig.as_deref(),
                tsconfig: &tsconfig,
                config: &config,
                codebase_config: &codebase_config,
                workspace: &workspace,
                root_visible_paths: &root_visible_paths,
                visible_paths: &visible_paths,
                sources: std::sync::Arc::clone(&sources),
                build_plan: graph_plan,
                graph_files: &graph_files,
                collect_graph_facts: false,
                covering_ownership: true,
                framework_plan: &framework_plan,
            },
        )?;
    let test_filter = crate::codebase::testing_analysis::test_filter::TestFileFilter::from_prepared_projects(
        &root,
        &config,
        &root_visible_paths,
        prepared_test_projects.project_filters(),
    );
    let prepared_graph =
        crate::codebase::dependencies::graph::prepare_graph_config_with_test_filter_and_workspace(
            &root,
            graph_plan,
            &codebase_config,
            &config,
            &visible_paths,
            test_filter.clone(),
            workspace,
        )?.for_signature_impact();
    let (mut fact_plan, mut fact_context) =
        crate::codebase::dependencies::graph::ts_fact_plan_and_context_for_plan_with_prepared(
            &root,
            graph_plan,
            &prepared_graph,
        );
    fact_plan.imports = true;
    fact_plan.function_calls = true;
    fact_plan.symbol_references = true;
    fact_plan.symbols = true;
    fact_plan.source = true;
    fact_context.set_visible_file_set(graph_files.visible_path_set());
    use crate::codebase::ts_source::facts::collect::components;
    let mut facts = crate::codebase::ts_source::facts::collect_ts_facts_with_session_and_context(
        &session,
        graph_files.indexable(),
        fact_plan,
        &fact_context,
    );
    let resolver = crate::codebase::dependencies::graph::GraphImportResolver::new(
        &tsconfig, Some(&tsconfig_catalog), &graph_files, None, None, &session,
    );
    let expansion = components::expand_missing_with_resolver(components::ExpandMissingRequest {
        seed_paths: &components::reader_sources(&graph_files),
        lookup: &facts,
        resolver: &resolver,
        workspace: prepared_graph.workspace(),
        visible: &graph_files,
        session: &session,
        plan: fact_plan,
        context: &fact_context,
        sources: &sources,
    });
    components::apply_expansion(&mut facts, expansion);
    crate::invocation::check_timeout()?;
    let graph = DepGraph::build_with_plan_files_prepared_config_facts_resolution_cache_and_session(
        crate::codebase::dependencies::graph::PreparedGraphBuild {
            root: &root,
            tsconfig: &tsconfig,
            tsconfig_catalog: Some(&tsconfig_catalog),
            plan: graph_plan,
            graph_files: &graph_files,
            config_path: args.config.as_deref(),
            prepared: &prepared_graph,
            facts: Some(&facts),
            import_resolution_cache: None,
            dotnet_facts: None,
            swift_facts: None,
            swift_reverse_seeds: None,
            visible_paths: Some(&visible_paths),
        },
        std::sync::Arc::clone(&session),
    );
    let graph = graph?;
    build_report_from_prepared(
        &PreparedReportContext {
            args,
            root: &root,
            tsconfig_catalog: &tsconfig_catalog,
            session: &session,
            graph_files: &graph_files,
            test_filter: &test_filter,
            workspace: prepared_graph.workspace(),
            graph: &graph,
            facts: &facts,
        },
        &target_file,
        symbol,
    )
}

pub(super) fn collect_report_with_prepared(
    args: &SymbolsArgs,
    root: &Path,
    prepared: PreparedSignatureImpact<'_>,
) -> Result<SignatureImpactReport> {
    if args.files.len() != 1 {
        bail!("signature-impact mode requires exactly one file");
    }
    let Some(symbol) = args.symbol.as_deref().filter(|value| !value.is_empty()) else {
        bail!("signature-impact mode requires --symbol <SYMBOL>");
    };
    let PreparedSignatureImpact {
        session,
        tsconfig_catalog,
        graph_files,
        test_filter,
        workspace,
        graph,
        facts,
    } = prepared;
    let cwd = std::env::current_dir().context("reading current directory")?;
    let target_file = signature_target(args, root, &cwd)?;
    build_report_from_prepared(
        &PreparedReportContext {
            args,
            root,
            tsconfig_catalog,
            session,
            graph_files,
            test_filter,
            workspace,
            graph,
            facts,
        },
        &target_file,
        symbol,
    )
}

fn signature_target(args: &SymbolsArgs, root: &Path, cwd: &Path) -> Result<PathBuf> {
    let target = crate::codebase::ts_resolver::normalize_path(
        &resolve_input_files(&args.files, root, cwd)[0],
    );
    super::ensure_supported_symbol_input(root, &target)?;
    Ok(target)
}
