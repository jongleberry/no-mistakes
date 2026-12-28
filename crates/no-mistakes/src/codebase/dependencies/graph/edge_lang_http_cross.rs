fn collect_cross_language_http_edges(
    inputs: &GraphEdgeBuildInputs<'_>,
    ts_facts: Option<&dyn TsFactLookup>,
    native_files: &[HttpClientFile<'_>],
    options: &GraphConfigOptions,
    session: &crate::codebase::analysis_session::AnalysisSession,
) -> Vec<Edge> {
    let mut edges = collect_native_to_ts_http_edges(inputs, ts_facts, native_files, options, session);
    if let Some(facts) = ts_facts {
        edges.extend(collect_ts_to_native_http_edges(inputs, facts, native_files, options));
    }
    edges
}

fn collect_native_to_ts_http_edges(
    inputs: &GraphEdgeBuildInputs<'_>,
    ts_facts: Option<&dyn TsFactLookup>,
    native_files: &[HttpClientFile<'_>],
    options: &GraphConfigOptions,
    session: &crate::codebase::analysis_session::AnalysisSession,
) -> Vec<Edge> {
    use crate::codebase::lang_frontends::{methods_compatible, normalize_route_pattern};
    use crate::codebase::ts_routes::matcher;

    let ts_routes = swift_typed_route_defs(&SwiftRouteDefInputs {
        route_projection: inputs.route_projection.clone(),
        root: inputs.root,
        tsconfig: inputs.tsconfig,
        tsconfig_catalog: inputs.tsconfig_catalog,
        all_files: inputs.graph_files.all(),
        config_options: options,
        ts_facts,
        session,
    });
    if inputs.route_projection.incomplete() {
        for caller in native_files.iter().filter(|file| !file.call_facts.is_empty()) {
            inputs.route_projection.client(caller.path, EdgeKind::HttpCall);
        }
    }
    if ts_routes.is_empty() {
        return Vec::new();
    }
    let normalized: Vec<(&Path, &str, String, bool)> = ts_routes
        .iter()
        .map(|(file, method, pattern, implicit_head)| {
            (file.as_path(), method.as_str(), normalize_route_pattern(pattern), *implicit_head)
        })
        .collect();
    let mut edges = Vec::new();
    for caller in native_files {
        for call in caller.call_facts {
            for (route_file, route_method, pattern, implicit_head) in &normalized {
                if *route_file != caller.path
                    && methods_compatible(&call.method, route_method, *implicit_head)
                    && matcher::matches(&call.path, pattern)
                {
                    edges.push((
                        NodeId::file_in(&inputs.interner, caller.path),
                        NodeId::file_in(&inputs.interner, route_file),
                        EdgeKind::HttpCall,
                    ));
                }
            }
        }
    }
    edges
}

fn collect_ts_to_native_http_edges(
    inputs: &GraphEdgeBuildInputs<'_>,
    facts: &dyn TsFactLookup,
    native_files: &[HttpClientFile<'_>],
    options: &GraphConfigOptions,
) -> Vec<Edge> {
    use crate::codebase::lang_frontends::{methods_compatible, normalize_route_pattern};
    use crate::codebase::ts_routes::matcher;

    if resolved_backend_prefixes(options).is_empty() {
        return Vec::new();
    }
    let native_routes: Vec<(&Path, &str, String, bool)> = native_files
        .iter()
        .filter(|file| route_file_allowed(inputs.root, file.path, options))
        .flat_map(|file| {
            file.route_facts.iter().map(move |r| {
                (
                    file.path,
                    r.method.as_str(),
                    normalize_route_pattern(&r.matching_path(file.routes)),
                    r.implicit_head,
                )
            })
        })
        .collect();
    if native_routes.is_empty() {
        return Vec::new();
    }
    let mut edges = Vec::new();
    for caller in inputs.graph_files.indexable() {
        let Some(file_facts) = facts.get_ts_facts(caller) else {
            continue;
        };
        for call in &file_facts.http_calls {
            let call_method = call.method.as_deref().unwrap_or("*");
            for (route_file, route_method, pattern, implicit_head) in &native_routes {
                if *route_file != caller.as_path()
                    && methods_compatible(call_method, route_method, *implicit_head)
                    && matcher::matches(&call.path, pattern)
                {
                    edges.push((
                        NodeId::file_in(&inputs.interner, caller),
                        NodeId::file_in(&inputs.interner, route_file),
                        EdgeKind::HttpCall,
                    ));
                }
            }
        }
    }
    edges
}

fn collect_native_route_defs(
    root: &Path,
    graph_files: &GraphFiles,
    options: &GraphConfigOptions,
    dotnet_facts: Option<&crate::codebase::dotnet::DotnetFactMap>,
    swift_facts: Option<&crate::codebase::swift::SwiftFactMap>,
    session: &crate::codebase::analysis_session::AnalysisSession,
) -> Vec<(PathBuf, String)> {
    use crate::codebase::lang_frontends::normalize_route_pattern;

    let mut defs = Vec::new();
    let config = lang_config_from_options(options);
    if !config_is_empty(&config) {
        let files = graph_files.all_shared();
        let sources = session.existing_sources_for(root).unwrap_or_else(|| {
            Arc::new(SourceStore::new_observed(
                Arc::new(crate::codebase::ts_source::FileInventory::from_paths(graph_files.all())),
                session.observer().cloned(),
            ))
        });
        let facts = session.lang_frontend_facts(root, &files, &config, &sources);
        for map in crate::codebase::lang_frontends::each_lang_map(&facts) {
            for file in map.files.values().filter(|f| route_file_allowed(root, &f.path, options)) {
                let projected = mounted_routes(root, file, map, options);
                let file = projected.as_ref().unwrap_or(file);
                defs.extend(file.routes.iter().map(|r| (file.path.clone(), normalize_route_pattern(&r.matching_path(&file.route_handlers)))));
            }
        }
    }
    if let Some(dotnet) = dotnet_facts {
        for file in dotnet.files.values().filter(|f| route_file_allowed(root, &f.path, options)) {
            defs.extend(file.routes.iter().map(|r| (file.path.clone(), normalize_route_pattern(&r.path))));
        }
    }
    if options.project_route_globset.is_some() {
        if let Some(swift) = swift_facts {
            for file in swift.files.values().filter(|f| route_file_allowed(root, &f.path, options)) {
                defs.extend(file.routes.iter().map(|r| (file.path.clone(), normalize_route_pattern(&r.path))));
            }
        }
    }
    defs
}

fn collect_backend_route_files(
    inputs: &GraphEdgeBuildInputs<'_>,
    session: &crate::codebase::analysis_session::AnalysisSession,
) -> crate::fx::PathSet {
    let mut files = crate::fx::fx_set();
    let Some(options) = inputs.config_options.filter(|_| inputs.plan.http) else {
        return files;
    };
    let allowed = |path: &Path| route_file_allowed(inputs.root, path, options);
    let config = lang_config_from_options(options);
    if !config_is_empty(&config) {
        let all_files = inputs.graph_files.all_shared();
        let sources = graph_edge_sources(session, inputs);
        let facts = session.lang_frontend_facts(inputs.root, &all_files, &config, &sources);
        for map in crate::codebase::lang_frontends::each_lang_map(&facts) {
            files.extend(map.files.values().filter(|f| {
                (!f.routes.is_empty() || !f.route_handlers.is_empty()) && allowed(&f.path)
            }).map(|f| f.path.clone()));
        }
    }
    if let Some(dotnet) = inputs.dotnet_facts {
        files.extend(dotnet.files.values().filter(|f| {
            (!f.routes.is_empty() || !f.route_handlers.is_empty()) && allowed(&f.path)
        }).map(|f| f.path.clone()));
    }
    if options.project_route_globset.is_some() {
        if let Some(swift) = inputs.swift_facts {
            files.extend(
                swift.files.values().filter(|f| !f.routes.is_empty() && allowed(&f.path)).map(|f| f.path.clone()),
            );
        }
    }
    files
}
