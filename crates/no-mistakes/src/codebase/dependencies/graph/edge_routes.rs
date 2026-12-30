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
    use globset::{GlobBuilder, GlobSetBuilder};

    let Some(config_options) = config_options else {
        return vec![];
    };
    let opts = &config_options.route;
    let project_route_globset = config_options.project_route_globset.as_ref();
    let has_project_routes = project_route_globset.is_some();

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

    let project_routes = project_route_globset.map_or(&[][..], |route_globset| {
        resolution.route_projection.routes(ProjectRouteDefInputs {
            root,
            all_files: graph_files.all(),
            tsconfig: resolution.tsconfig,
            tsconfig_catalog: resolution.tsconfig_catalog,
            route_globset,
            facts,
            test_filter: config_options.test_filter.as_ref(),
            session: resolution.session,
        })
    });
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

    let mut all_defs = project_server_route_defs(root, project_routes);
    let backend_defs =
        if !opts.backend_pattern.is_empty() && !opts.backend_register_object.is_empty() {
            match GlobBuilder::new(&opts.backend_pattern)
                .literal_separator(false)
                .build()
            {
                Ok(glob) => {
                    let mut gb = GlobSetBuilder::new();
                    gb.add(glob);
                    let gs = gb
                        .build()
                        .expect("globset with one validated backend route glob should build");
                    collect_backend_routes_from_graph_inputs(
                        root,
                        graph_files.all(),
                        &opts.backend_register_object,
                        &gs,
                        facts,
                        config_options.test_filter.as_ref(),
                    )
                }
                Err(_) => Vec::new(),
            }
        } else {
            Vec::new()
        };
    all_defs.extend(backend_defs);
    all_defs.extend(collect_native_route_defs(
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
    if let Some(frontend_abs) = frontend_abs.as_deref() {
        let defs = defs_frontend::collect_frontend_routes_from_files(frontend_abs, graph_files.all());
        for link in &frontend_links {
            all_defs.extend(defs_frontend::collect_frontend_routes_from_files(link, graph_files.all()));
            if graph_files.contains_visible(link) {
                all_defs.extend(defs.iter().map(|(_, pattern)| (link.clone(), pattern.clone())));
            }
        }
        all_defs.extend(defs);
    }
    all_defs.sort();
    all_defs.dedup();
    all_defs.extend(crate::routes::rewrites::expand_rewrites_as_tuples(
        &config_options.rewrites,
        &all_defs,
    ));
    all_defs.sort();
    all_defs.dedup();
    if all_defs.is_empty() && !resolution.route_projection.incomplete() {
        return edges;
    }

    let mut pattern_to_files: HashMap<String, Vec<PathBuf>> = HashMap::new();
    for (file, pattern) in &all_defs {
        pattern_to_files
            .entry(pattern.clone())
            .or_default()
            .push(file.clone());
    }
    let mut all_patterns: Vec<String> = pattern_to_files.keys().cloned().collect();
    all_patterns.sort();
    let backend_prefixes = route_backend_prefixes(config_options);
    let backend_exact = opts.backend_exact_paths.clone();
    let has_backend_filter = !backend_prefixes.is_empty() || !backend_exact.is_empty();

    let scan_files = route_scan_files(root, opts, graph_files);

    edges.par_extend(scan_files.into_par_iter().flat_map_iter(|path| {
        let mut edges = Vec::new();
        let mut push_edges_for_refs = |route_patterns: Vec<&str>| {
            for route_pattern in route_patterns {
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
                push_matching_route_edges(
                    &mut edges,
                    &path,
                    route_pattern,
                    &all_patterns,
                    &pattern_to_files,
                    frontend_abs.as_deref(),
                    interner,
                );
            }
        };
        if let Some(file_facts) = facts.and_then(|facts| facts.get_ts_facts(&path)) {
            push_edges_for_refs(
                file_facts
                    .route_refs
                    .iter()
                    .map(|route_ref| route_ref.pattern.as_str())
                    .collect(),
            );
            let helper_patterns = route_helper_ref_patterns(
                &path,
                file_facts,
                facts.expect("route facts are available when file facts were found"),
                resolver,
                graph_files,
            );
            push_edges_for_refs(helper_patterns.iter().map(String::as_str).collect());
        }
        edges
    }));
    edges.sort();
    edges.dedup();
    edges
}
