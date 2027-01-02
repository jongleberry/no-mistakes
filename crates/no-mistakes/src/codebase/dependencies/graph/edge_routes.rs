struct RouteGraphResolution<'a> {
    route_projection: Arc<RouteProjection>,
    tsconfig: &'a TsConfig,
    tsconfig_catalog: Option<&'a crate::codebase::ts_resolver::TsConfigCatalog>,
    session: &'a crate::codebase::analysis_session::AnalysisSession,
    plan: GraphBuildPlan,
    dotnet_facts: Option<&'a crate::codebase::dotnet::DotnetFactMap>,
    swift_facts: Option<&'a crate::codebase::swift::SwiftFactMap>,
}

fn collect_route_edges_with_graph_files(
    root: &Path,
    resolution: RouteGraphResolution<'_>,
    resolver: &dyn ImportResolution,
    graph_files: &GraphFiles,
    facts: Option<&dyn TsFactLookup>,
    config_options: Option<&GraphConfigOptions>,
    interner: &PathInterner,
) -> Vec<Edge> {
    use crate::codebase::ts_routes::defs_frontend;

    let Some(config_options) = config_options else {
        return vec![];
    };
    let opts = &config_options.route;
    let project_route_globset = config_options.project_route_globset.as_ref();
    let has_project_routes = project_route_globset.is_some() || config_options.next_metadata_active;

    if !has_project_routes
        && (opts.backend_pattern.is_empty() || opts.backend_register_object.is_empty())
        && opts.frontend_root.is_empty()
        && !(has_native_http_routes(config_options)
            && (!opts.backend_prefixes.is_empty()
                || !opts.backend_exact_paths.is_empty()
                || !opts.scan_patterns.is_empty()))
    {
        return vec![];
    }

    let project_routes = if has_project_routes {
        resolution.route_projection.routes(project_route_def_inputs(
            root,
            graph_files.all(),
            resolution.tsconfig,
            resolution.tsconfig_catalog,
            facts,
            resolution.session,
            config_options,
        ))
    } else {
        &[]
    };
    let mut edges = if project_http_calls_configured(resolution.plan, config_options) {
        collect_project_http_edges(
            root,
            graph_files.indexable(),
            facts,
            project_routes,
            &resolution.route_projection,
            interner,
            resolution.plan.barrel_reexport_selectors && !resolution.plan.symbol_import_selectors,
        )
    } else {
        Vec::new()
    };
    if !resolution.plan.routes {
        return edges;
    }

    let mut all_defs = project_server_typed_route_defs(root, project_routes);
    all_defs.extend(collect_backend_defs_for_route_options(
        root,
        graph_files.all(),
        opts,
        facts,
        config_options.test_filter.as_ref(),
    ));
    all_defs.extend(collect_native_typed_route_defs(
        root,
        graph_files,
        config_options,
        resolution.dotnet_facts,
        resolution.swift_facts,
        resolution.session,
    ));
    let (frontend_abs, frontend_links) = if !opts.frontend_root.is_empty() {
        let path = no_mistakes_invocation::RepoPath::resolve_os_path(root, &opts.frontend_root);
        let targets = graph_files.linked_inputs.as_ref()
            .map(|links| links.route_root_targets(&path)).unwrap_or_default();
        let mut roots = LinkedInputs::candidates(path, targets);
        (roots.pop(), roots)
    } else {
        (None, Vec::new())
    };
    if frontend_abs.is_none() {
        add_page_siblings(&mut all_defs, &config_options.next_metadata_apps, graph_files.all(), facts);
    }
    if let Some(frontend_abs) = frontend_abs.as_deref() {
        let defs: Vec<RouteDef> =
            defs_frontend::collect_frontend_routes_from_files(frontend_abs, graph_files.all())
                .into_iter()
                .map(|(file, pattern)| RouteDef::page(file, pattern))
                .collect();
        for link in &frontend_links {
            all_defs.extend(
                defs_frontend::collect_frontend_routes_from_files(link, graph_files.all())
                    .into_iter()
                    .map(|(file, pattern)| RouteDef::page(file, pattern)),
            );
            if graph_files.contains_visible(link) {
                all_defs.extend(
                    defs.iter()
                        .map(|def| RouteDef::page(link.clone(), def.pattern.clone())),
                );
            }
        }
        all_defs.extend(defs);
    }
    all_defs.sort();
    all_defs.dedup();
    all_defs.extend(expand_rewrites_typed(&config_options.rewrites, &all_defs));
    all_defs.sort();
    all_defs.dedup();
    if all_defs.is_empty() && !resolution.route_projection.incomplete() {
        return edges;
    }

    let mut pattern_defs: HashMap<String, Vec<&RouteDef>> = HashMap::new();
    for def in &all_defs {
        pattern_defs.entry(def.pattern.clone()).or_default().push(def);
    }
    let mut all_patterns: Vec<String> = pattern_defs.keys().cloned().collect();
    all_patterns.sort();
    let backend_prefixes = route_backend_prefixes(config_options);
    let backend_exact = opts.backend_exact_paths.clone();
    let has_backend_filter = !backend_prefixes.is_empty() || !backend_exact.is_empty();

    let scan_files = route_scan_files(root, opts, graph_files);
    let match_target = RouteMatchTarget {
        pattern_defs: &pattern_defs,
        all_patterns: &all_patterns,
        frontend_root: frontend_abs.as_deref(),
        recall_route_matching: resolution.plan.recall_route_matching,
        interner,
        route_projection: &resolution.route_projection,
    };

    edges.par_extend(scan_files.into_par_iter().flat_map_iter(|path| {
        let mut edges = Vec::new();
        let mut push_edges_for_refs = |route_refs: Vec<(&str, Option<&str>)>| {
            for (route_pattern, call_method) in route_refs {
                if route_pattern_should_skip(
                    route_pattern,
                    &backend_prefixes,
                    &backend_exact,
                    has_backend_filter,
                    opts.frontend_root.is_empty(),
                ) {
                    continue;
                }
                resolution.route_projection.client(&path, EdgeKind::RouteRef);
                push_matching_typed_route_edges(
                    &mut edges,
                    &path,
                    route_pattern,
                    call_method,
                    &match_target,
                );
            }
        };
        if let Some(file_facts) = facts.and_then(|facts| facts.get_ts_facts(&path)) {
            push_edges_for_refs(
                file_facts
                    .route_refs
                    .iter()
                    .map(|route_ref| (route_ref.pattern.as_str(), route_ref.method.as_deref()))
                    .collect(),
            );
            let helper_patterns = route_helper_ref_patterns_with_methods(
                &path,
                file_facts,
                facts.expect("route facts are available when file facts were found"),
                resolver,
                graph_files,
            );
            push_edges_for_refs(
                helper_patterns
                    .iter()
                    .map(|(pattern, method)| (pattern.as_str(), method.as_deref()))
                    .collect(),
            );
        }
        edges
    }));
    edges.sort();
    edges.dedup();
    edges
}
