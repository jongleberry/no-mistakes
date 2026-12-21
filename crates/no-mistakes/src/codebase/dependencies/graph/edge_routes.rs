struct RouteGraphResolution<'a> {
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

    let project_routes = project_route_globset.map_or_else(Vec::new, |route_globset| {
        collect_project_server_routes(ProjectRouteDefInputs {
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
            &project_routes,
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
        root, graph_files, config_options, resolution.dotnet_facts, resolution.swift_facts, resolution.session,
    ));
    if !opts.frontend_root.is_empty() {
        let frontend_abs = no_mistakes_invocation::RepoPath::resolve_os_path(root, &opts.frontend_root);
        all_defs.extend(defs_frontend::collect_frontend_routes_from_files(&frontend_abs, graph_files.all()));
    }
    all_defs.sort();
    all_defs.dedup();
    all_defs.extend(crate::routes::rewrites::expand_rewrites_as_tuples(&config_options.rewrites, &all_defs));
    all_defs.sort();
    all_defs.dedup();
    if all_defs.is_empty() {
        return edges;
    }

    let mut pattern_to_files: HashMap<String, Vec<PathBuf>> = HashMap::new();
    for (file, pattern) in &all_defs {
        pattern_to_files.entry(pattern.clone()).or_default().push(file.clone());
    }
    let mut all_patterns: Vec<String> = pattern_to_files.keys().cloned().collect();
    all_patterns.sort();
    let backend_prefixes = route_backend_prefixes(config_options);
    let backend_exact = opts.backend_exact_paths.clone();
    let has_backend_filter = !backend_prefixes.is_empty() || !backend_exact.is_empty();

    let scan_globs: Vec<String> = if opts.scan_patterns.is_empty() {
        vec!["**/*.tsx".into(), "**/*.ts".into(), "**/*.mts".into()]
    } else {
        opts.scan_patterns.clone()
    };
    let mut scan_gb = GlobSetBuilder::new();
    for glob in scan_globs.iter().filter_map(|g| Glob::new(g).ok()) {
        scan_gb.add(glob);
    }
    let scan_patterns = scan_gb
        .build()
        .expect("globset with individually validated scan globs should build");

    let scan_files: Vec<PathBuf> = graph_files
        .all()
        .iter()
        .filter(|p| {
            p.strip_prefix(root)
                .map(|rel| scan_patterns.is_match(rel))
                .unwrap_or(false)
        })
        .cloned()
        .collect();

    edges.par_extend(scan_files
        .into_par_iter()
        .flat_map_iter(|path| {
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
                    push_matching_route_edges(
                        &mut edges,
                        &path,
                        route_pattern,
                        &all_patterns,
                        &pattern_to_files,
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
