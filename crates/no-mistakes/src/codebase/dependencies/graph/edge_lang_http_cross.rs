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
    use crate::codebase::lang_frontends::normalize_route_pattern;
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
    let recall = inputs.plan.recall_route_matching;
    let mut edges = Vec::new();
    for caller in native_files {
        for call in caller.call_facts {
            let explicit_head = !recall
                && call.method.eq_ignore_ascii_case("HEAD")
                && normalized.iter().any(|(_, rm, pattern, _)| {
                    rm.eq_ignore_ascii_case("HEAD") && matcher::matches(&call.path, pattern)
                });
            let mut eligible = Vec::new();
            for (route_file, route_method, pattern, implicit_head) in &normalized {
                let path_ok = if recall {
                    matcher::matches_for_test_plan(&call.path, pattern)
                } else {
                    matcher::matches(&call.path, pattern)
                };
                if *route_file != caller.path
                    && path_ok
                    && (recall
                        || crate::codebase::lang_frontends::call_method_matches_route(
                            Some(&call.method),
                            route_method,
                            *implicit_head,
                            explicit_head,
                        ))
                {
                    eligible.push((*route_file, pattern));
                }
            }
            matcher::prefer_plain_siblings(&call.path, &mut eligible, |(_, pattern)| pattern);
            for (route_file, _) in eligible {
                edges.push((
                    NodeId::file_in(&inputs.interner, caller.path),
                    NodeId::file_in(&inputs.interner, route_file),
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
    use crate::codebase::lang_frontends::{call_method_matches_route, normalize_route_pattern};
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
    let recall = inputs.plan.recall_route_matching;
    let mut edges = Vec::new();
    for caller in inputs.graph_files.indexable() {
        let Some(file_facts) = facts.get_ts_facts(caller) else {
            continue;
        };
        for call in &file_facts.http_calls {
            let call_method = call.method.as_deref();
            let explicit_head = !recall
                && call_method.is_some_and(|m| m.eq_ignore_ascii_case("HEAD"))
                && native_routes.iter().any(|(_, rm, pattern, _)| {
                    rm.eq_ignore_ascii_case("HEAD") && matcher::matches(&call.path, pattern)
                });
            let mut eligible = Vec::new();
            for (route_file, route_method, pattern, implicit_head) in &native_routes {
                let path_ok = if recall {
                    matcher::matches_for_test_plan(&call.path, pattern)
                } else {
                    matcher::matches(&call.path, pattern)
                };
                if *route_file != caller.as_path()
                    && path_ok
                    && (recall
                        || call_method_matches_route(
                            call_method,
                            route_method,
                            *implicit_head,
                            explicit_head,
                        ))
                {
                    eligible.push((*route_file, pattern));
                }
            }
            matcher::prefer_plain_siblings(&call.path, &mut eligible, |(_, pattern)| pattern);
            for (route_file, _) in eligible {
                edges.push((
                    NodeId::file_in(&inputs.interner, caller),
                    NodeId::file_in(&inputs.interner, route_file),
                    EdgeKind::HttpCall,
                ));
            }
        }
    }
    edges
}

include!("edge_lang_http_defs.rs");
