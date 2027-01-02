fn collect_cross_language_http_edges(
    inputs: &GraphEdgeBuildInputs<'_>,
    ts_facts: Option<&dyn TsFactLookup>,
    native_files: &[HttpClientFile<'_>],
    options: &GraphConfigOptions,
    session: &crate::codebase::analysis_session::AnalysisSession,
) -> Vec<Edge> {
    let mut edges =
        collect_native_to_ts_http_edges(inputs, ts_facts, native_files, options, session);
    if let Some(facts) = ts_facts {
        edges.extend(collect_ts_to_native_http_edges(
            inputs,
            facts,
            native_files,
            options,
        ));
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
    use crate::codebase::lang_frontends::normalize_route_pattern;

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
        for caller in native_files
            .iter()
            .filter(|file| !file.call_facts.is_empty())
        {
            inputs
                .route_projection
                .client(caller.path, EdgeKind::HttpCall);
        }
    }
    if ts_routes.is_empty() {
        return Vec::new();
    }
    let normalized: Vec<_> = ts_routes
        .into_iter()
        .map(|(file, method, pattern, implicit_head)| RouteDef {
            file,
            method,
            pattern: normalize_route_pattern(&pattern),
            implicit_head,
            is_page: false,
        })
        .collect();
    let recall = inputs.plan.recall_route_matching;
    let mut edges = Vec::new();
    for caller in native_files {
        for call in caller.call_facts {
            for def in matching_http_routes(
                caller.path,
                &call.path,
                Some(&call.method),
                recall,
                &normalized,
            ) {
                edges.push((
                    NodeId::file_in(&inputs.interner, caller.path),
                    NodeId::file_in(&inputs.interner, &def.file),
                    EdgeKind::HttpCall,
                ));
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
    use crate::codebase::lang_frontends::normalize_route_pattern;

    if resolved_backend_prefixes(options).is_empty() {
        return Vec::new();
    }
    let native_routes: Vec<_> = native_files
        .iter()
        .filter(|file| route_file_allowed(inputs.root, file.path, options))
        .flat_map(|file| {
            file.route_facts.iter().map(move |r| RouteDef {
                file: file.path.to_owned(),
                method: r.method.clone(),
                pattern: normalize_route_pattern(&r.matching_path(file.routes)),
                implicit_head: r.implicit_head,
                is_page: false,
            })
        })
        .collect();
    if native_routes.is_empty() {
        return Vec::new();
    }
    let recall = inputs.plan.recall_route_matching;
    let mut edges = Vec::new();
    for caller in inputs.graph_files.indexable() {
        let Some(file_facts) = facts.get_ts_facts(caller) else {
            continue;
        };
        for call in &file_facts.http_calls {
            for def in matching_http_routes(
                caller,
                &call.path,
                call.method.as_deref(),
                recall,
                &native_routes,
            ) {
                edges.push((
                    NodeId::file_in(&inputs.interner, caller),
                    NodeId::file_in(&inputs.interner, &def.file),
                    EdgeKind::HttpCall,
                ));
            }
        }
    }
    edges
}

include!("edge_lang_http_defs.rs");
