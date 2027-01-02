fn request_needs_reverse_graph(options: &AnalyzeProjectOptions) -> bool {
    options.reports.iter().any(|request| {
        matches!(
            super::graph_direction(&request.report_type),
            Some(Direction::Dependents)
        )
    })
}

fn graph_build_plan(options: &AnalyzeProjectOptions) -> Result<GraphBuildPlan> {
    let mut plan = GraphBuildPlan::default();
    for request in &options.reports {
        if super::graph_direction(&request.report_type).is_some() {
            let args = super::traverse_args(request, options)?;
            let allowed = relationship_filter(&args.relationships);
            plan.include(GraphBuildPlan::from_allowed(allowed.as_ref()).with_import_roles(true).with_symbols(
                no_mistakes::codebase::dependencies::traversal_needs_symbol_facts(&args),
            ));
        } else if request.report_type == "importUsages" {
            plan.include(GraphBuildPlan {
                imports: true,
                ..Default::default()
            });
        } else if request.report_type == "symbols"
            && request.options.get("mode").and_then(Value::as_str) == Some("signature-impact")
            && !request_has_language_file(request, options)
        {
            plan.include(no_mistakes::codebase::symbols::signature_impact_graph_plan());
        } else if request.report_type == "flow" {
            let raw = super::flow_options(request, options)?;
            let parsed: crate::options::FlowOptions = serde_json::from_str(&raw)?;
            let flow = crate::project::build_flow_options(parsed)?;
            let allowed = relationship_filter(&flow.relationships);
            plan.include(GraphBuildPlan::from_allowed(allowed.as_ref()).with_symbols(true));
        } else if request.report_type == "effects" {
            plan.include(GraphBuildPlan {
                calls: true,
                effect_selectors: true,
                ..runtime_import_graph_plan()
            });
        } else if request.report_type == "resolveCheckDependencies" {
            // Its rows include `new URL("./file", import.meta.url)` references.
            plan.resources = true;
        } else if request.report_type == "rscCallers" {
            plan.include(runtime_import_graph_plan());
        }
    }
    Ok(plan)
}

fn framework_preparation_plan(
    options: &AnalyzeProjectOptions,
    graph_plan: GraphBuildPlan,
) -> Result<no_mistakes::codebase::testing_analysis::plan::FrameworkPreparationPlan> {
    let mut plan = no_mistakes::codebase::testing_analysis::plan::FrameworkPreparationPlan::for_graph(graph_plan);
    for request in &options.reports {
        if super::graph_direction(&request.report_type).is_some() {
            let args = super::traverse_args(request, options)?;
            plan.include_framework_names(args.tests.iter().map(String::as_str));
        }
    }
    Ok(plan)
}

fn with_vitest_check_framework(
    mut plan: no_mistakes::codebase::testing_analysis::plan::FrameworkPreparationPlan,
    check_config: Option<&no_mistakes::config::v2::NoMistakesConfig>,
    root: &Path,
    visible_paths: &[PathBuf],
    has_non_check_report: bool,
) -> (
    no_mistakes::codebase::testing_analysis::plan::FrameworkPreparationPlan,
    std::collections::HashSet<PathBuf>,
) {
    let Some(config) = check_config.filter(|config| {
        (no_mistakes::codebase::testing_analysis::hooks().vitest_roots_configured)(config)
    }) else {
        return (plan, Default::default());
    };
    let mut excluded = if has_non_check_report {
        plan.excluded_config_paths(root, config, visible_paths)
    } else {
        Default::default()
    };
    plan.include_framework_names(["vitest"]);
    if !excluded.is_empty() {
        let still_excluded = plan.excluded_config_paths(root, config, visible_paths);
        excluded.retain(|path| !still_excluded.contains(path));
    }
    (plan, excluded)
}

fn check_fact_plan(
    options: &AnalyzeProjectOptions,
    traversal: &SharedTraversalContext,
) -> Result<no_mistakes::codebase::check_facts::CheckFactPlan> {
    let mut graph =
        no_mistakes::codebase::dependencies::graph::ts_fact_plan_and_context_for_plan_with_prepared(
            traversal.root(),
            traversal.build_plan(),
            traversal.prepared_graph(),
        );
    let queue = options
        .reports
        .iter()
        .any(|request| super::is_queue_report(&request.report_type));
    let react = options
        .reports
        .iter()
        .any(|request| super::is_react_report(&request.report_type));
    let react_usages = options
        .reports
        .iter()
        .any(|request| request.report_type == "reactUsages");
    let symbols = options.reports.iter().any(|request| {
        request.report_type == "symbols" && !request_has_language_file(request, options)
    });
    let signature = options.reports.iter().any(|request| {
        request.report_type == "symbols"
            && request.options.get("mode").and_then(Value::as_str) == Some("signature-impact")
            && !request_has_language_file(request, options)
    });
    graph.0.source |= signature;
    let requested = |name: &str| options.reports.iter().any(|r| r.report_type == name);
    graph.0.string_literals = requested("stringLiterals");
    graph.0.erased_imports |= requested("resolveCheckDependencies");
    let call_property_files = static_call_property_files(options)?;
    graph.0.static_calls = !call_property_files.is_empty();
    graph.1.static_call_files = std::sync::Arc::new(call_property_files.into_iter().collect());
    let sql_targets = sql_relation_targets(Some(traversal), options)?.0;
    graph.0.sql_relations = !sql_targets.is_empty();
    graph.1.sql_relation_targets = std::sync::Arc::new(sql_targets);
    if options.reports.iter().any(|request| {
        request.report_type == "callSites" && !request_has_language_file(request, options)
    }) {
        graph.0.imports = true;
        graph.0.function_calls = true;
        graph.0.symbol_references = true;
        graph.0.value_flow = true;
        graph.0.call_sites = true;
        graph.0.symbols = true;
    }
    if has_server_report(options) {
        graph.0.route_refs = true;
        graph.0.server_routes = true;
        graph.0.project_http_calls |= !traversal.config().tests.playwright.http_client_helpers.is_empty();
        graph.0.module_bindings |= graph.0.project_http_calls;
        graph.0.next_mappings = true;
        graph.0.imports = true;
        no_mistakes::server_routes::configure_fact_context(
            &mut graph.1,
            traversal.root(),
            traversal.config(),
        );
    }
    for request in &options.reports {
        if request.report_type == "rscCallers" {
            graph.0.rsc_environment = true;
        } else if request.report_type == "effects" {
            let parsed = super::options::effects_options(request, options)?;
            let kind = parsed
                .kind
                .as_deref()
                .context("kind is required for effects")?;
            let selection = no_mistakes::effects_query::selection_from_config(
                traversal.config(),
                kind,
                &parsed.categories,
            )?;
            graph.0.effect_calls = true;
            graph.0.function_calls = true;
            graph.0.symbol_references = true;
            for function in no_mistakes::effects_query::selection_fact_functions(&selection) {
                graph.1.effect_functions.insert(function, None);
            }
        }
    }
    if queue && graph.1.kafka_ts_glob.is_none() {
        graph.1.kafka_ts_glob = no_mistakes::codebase::lang_frontends::kafka_ts_glob_from_v2(traversal.config());
    }
    Ok(no_mistakes::codebase::check_facts::CheckFactPlan {
        queue,
        queue_factory_names: traversal.config().queues.factories.queue_names(),
        queue_factory_roles: traversal.config().queue_factory_roles(),
        react, react_usages, symbols: symbols || react_usages,
        legacy_symbol_paths: legacy_symbol_target_files(options, traversal.root())?,
        source: signature, graph: graph.0, graph_context: graph.1,
        ..Default::default()
    })
}

fn runtime_import_graph_plan() -> GraphBuildPlan {
    let allowed = std::collections::HashSet::from([
        no_mistakes::codebase::dependencies::EdgeKind::Import,
        no_mistakes::codebase::dependencies::EdgeKind::DynamicImport,
        no_mistakes::codebase::dependencies::EdgeKind::Require,
        no_mistakes::codebase::dependencies::EdgeKind::WorkspaceImport,
    ]);
    GraphBuildPlan::from_allowed(Some(&allowed))
}
