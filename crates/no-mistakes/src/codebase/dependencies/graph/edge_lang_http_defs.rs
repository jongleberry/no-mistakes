fn collect_native_typed_route_defs(
    root: &Path,
    graph_files: &GraphFiles,
    options: &GraphConfigOptions,
    dotnet_facts: Option<&crate::codebase::dotnet::DotnetFactMap>,
    swift_facts: Option<&crate::codebase::swift::SwiftFactMap>,
    session: &crate::codebase::analysis_session::AnalysisSession,
) -> Vec<RouteDef> {
    use crate::codebase::lang_frontends::normalize_route_pattern;

    let mut defs = Vec::new();
    let config = lang_config_from_options(options);
    if !config_is_empty(&config) {
        let files = graph_files.all_shared();
        let sources = session.existing_sources_for(root).unwrap_or_else(|| {
            Arc::new(SourceStore::new_observed(
                Arc::new(crate::codebase::ts_source::FileInventory::from_paths(
                    graph_files.all(),
                )),
                session.observer().cloned(),
            ))
        });
        let facts = session.lang_frontend_facts(root, &files, &config, &sources);
        for map in crate::codebase::lang_frontends::each_lang_map(&facts) {
            for file in map
                .files
                .values()
                .filter(|f| route_file_allowed(root, &f.path, options))
            {
                let projected = mounted_routes(root, file, map, options);
                let file = projected.as_ref().unwrap_or(file);
                defs.extend(file.routes.iter().map(|r| RouteDef {
                    file: file.path.clone(),
                    pattern: normalize_route_pattern(&r.matching_path(&file.route_handlers)),
                    method: r.method.clone(),
                    implicit_head: r.implicit_head,
                    is_page: false,
                }));
            }
        }
    }
    if let Some(dotnet) = dotnet_facts {
        for file in dotnet
            .files
            .values()
            .filter(|f| route_file_allowed(root, &f.path, options))
        {
            defs.extend(file.routes.iter().map(|r| RouteDef {
                file: file.path.clone(),
                pattern: normalize_route_pattern(&r.path),
                method: r.method.clone(),
                implicit_head: r.implicit_head,
                is_page: false,
            }));
        }
    }
    if options.project_route_globset.is_some() {
        if let Some(swift) = swift_facts {
            for file in swift
                .files
                .values()
                .filter(|f| route_file_allowed(root, &f.path, options))
            {
                defs.extend(file.routes.iter().map(|r| RouteDef {
                    file: file.path.clone(),
                    pattern: normalize_route_pattern(&r.path),
                    method: r.method.clone(),
                    implicit_head: r.implicit_head,
                    is_page: false,
                }));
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
            files.extend(
                map.files
                    .values()
                    .filter(|f| {
                        (!f.routes.is_empty() || !f.route_handlers.is_empty()) && allowed(&f.path)
                    })
                    .map(|f| f.path.clone()),
            );
        }
    }
    if let Some(dotnet) = inputs.dotnet_facts {
        files.extend(
            dotnet
                .files
                .values()
                .filter(|f| {
                    (!f.routes.is_empty() || !f.route_handlers.is_empty()) && allowed(&f.path)
                })
                .map(|f| f.path.clone()),
        );
    }
    if options.project_route_globset.is_some() {
        if let Some(swift) = inputs.swift_facts {
            files.extend(
                swift
                    .files
                    .values()
                    .filter(|f| !f.routes.is_empty() && allowed(&f.path))
                    .map(|f| f.path.clone()),
            );
        }
    }
    files
}
