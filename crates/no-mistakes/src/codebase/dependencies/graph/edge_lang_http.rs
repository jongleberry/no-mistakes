include!("edge_lang_http_cross.rs");
include!("mount_gaps.rs");

fn collect_lang_http_client_edges(
    inputs: &GraphEdgeBuildInputs<'_>,
    ts_facts: Option<&dyn TsFactLookup>,
    session: &crate::codebase::analysis_session::AnalysisSession,
    supplemental: &mut Vec<Edge>,
) -> Vec<Edge> {
    let Some(options) = inputs.config_options else {
        return Vec::new();
    };
    let config = lang_config_from_options(options);
    let facts = (!config_is_empty(&config)).then(|| {
        let files = inputs.graph_files.all_shared();
        let sources = graph_edge_sources(session, inputs);
        session.lang_frontend_facts(inputs.root, &files, &config, &sources)
    });
    let mut mounted = std::collections::BTreeMap::new();
    let mut files = Vec::new();
    if let Some(facts) = &facts {
        let mut gaps = Vec::new();
        for file in facts.python.files.values() {
            if let Some(routes) = mounted_routes(inputs.root, file, &facts.python, options) {
                mounted.insert(&file.path, routes);
            }
            let projected = mounted.get(&file.path).unwrap_or(file);
            if !projected.route_diagnostics.is_empty()
                && route_file_allowed(inputs.root, &file.path, options)
                && !options.test_filter.as_ref().is_some_and(|filter| filter.is_match(inputs.root, &file.path))
            {
                gaps.extend(projected.route_diagnostics.iter().map(|(line, message)| (file.path.clone(), *line, message.clone())));
            }
        }
        if !gaps.is_empty() {
            graph_edge_sources(session, inputs).record_django_route_gaps(inputs.root, gaps);
        }
        files.extend(
            crate::codebase::lang_frontends::each_lang_map(facts)
                .into_iter()
                .flat_map(|map| map.files.values())
                .map(|file| HttpClientFile {
                    path: file.path.as_path(),
                    calls: &file.http_calls,
                    call_facts: &file.http_call_facts,
                    routes: &mounted.get(&file.path).unwrap_or(file).route_handlers,
                    route_facts: &mounted.get(&file.path).unwrap_or(file).routes,
                }),
        );
    }
    extend_dotnet_http_client_files(inputs.dotnet_facts, &mut files);
    extend_swift_http_client_files(
        inputs.swift_facts,
        options.project_route_globset.is_some(),
        &mut files,
    );
    if let Some(facts) = &facts {
        inputs.route_projection.mounts.get_or_init(|| mount_gaps(inputs.root, options, facts));
    }
    let extra = facts.iter().flat_map(|facts| &facts.python.python_clients);
    let mut edges = match_http_clients(&files, &inputs.interner, |path| {
        route_file_allowed(inputs.root, path, options)
    }, extra, supplemental);
    edges.extend(collect_cross_language_http_edges(
        inputs, ts_facts, &files, options, session,
    ));
    edges.sort();
    edges.dedup();
    // If a literal already reached this route, the edge still proves impact.
    supplemental.retain(|edge| edges.binary_search(edge).is_err());
    edges
}

include!("edge_lang_http_files.rs");

struct HttpClientFile<'a> {
    path: &'a Path,
    calls: &'a [String],
    call_facts: &'a [crate::codebase::lang_frontends::NativeHttpCallFact],
    routes: &'a [(String, String)],
    route_facts: &'a [crate::codebase::lang_frontends::NativeRouteFact],
}

fn match_http_clients<'a>(
    files: &[HttpClientFile<'_>],
    interner: &PathInterner,
    route_allowed: impl Fn(&Path) -> bool,
    extra: impl Iterator<Item = (&'a PathBuf, &'a Vec<String>)>,
    supplemental: &mut Vec<Edge>,
) -> Vec<Edge> {
    use crate::codebase::lang_frontends::{methods_compatible, normalize_route_pattern};
    use crate::codebase::ts_routes::matcher;

    let mut callers = files
        .iter()
        .filter(|file| !file.calls.is_empty() || !file.call_facts.is_empty())
        .peekable();
    let mut extra = extra.peekable();
    if callers.peek().is_none() && extra.peek().is_none() {
        return Vec::new();
    }
    let routes: Vec<(&Path, &str, String, bool)> = files
        .iter()
        .filter(|file| route_allowed(file.path))
        .flat_map(|file| {
            let typed = file.route_facts.iter().map(move |r| {
                (
                    file.path,
                    r.method.as_str(),
                    normalize_route_pattern(&r.matching_path(file.routes)),
                    r.implicit_head,
                )
            });
            let untyped = file
                .route_facts
                .is_empty()
                .then_some(file.routes.iter())
                .into_iter()
                .flatten()
                .map(move |(route, _)| (file.path, "*", normalize_route_pattern(route), false));
            typed.chain(untyped)
        })
        .collect();
    if routes.is_empty() {
        return Vec::new();
    }
    let mut edges = Vec::new();
    let untyped = |path: &Path, calls: &[String], output: &mut Vec<Edge>| {
        for call in calls {
            for (route_file, _, pattern, _) in &routes {
                if *route_file != path && matcher::matches(call, pattern) {
                    output.push((NodeId::file_in(interner, path), NodeId::file_in(interner, route_file), EdgeKind::HttpCall));
                }
            }
        }
    };
    for (path, calls) in extra {
        untyped(path, calls, supplemental);
    }
    supplemental.sort();
    supplemental.dedup();
    for caller in callers {
        if !caller.call_facts.is_empty() {
            for call in caller.call_facts {
                for (route_file, route_method, pattern, implicit_head) in &routes {
                    if *route_file != caller.path
                        && methods_compatible(&call.method, route_method, *implicit_head)
                        && matcher::matches(&call.path, pattern)
                    {
                        edges.push((
                            NodeId::file_in(interner, caller.path),
                            NodeId::file_in(interner, route_file),
                            EdgeKind::HttpCall,
                        ));
                    }
                }
            }
        } else {
            untyped(caller.path, caller.calls, &mut edges);
        }
    }
    edges.sort();
    edges.dedup();
    edges
}

fn mounted_routes(
    root: &Path,
    file: &LangFileFacts,
    map: &crate::codebase::lang_frontends::LangFactMap,
    options: &GraphConfigOptions,
) -> Option<LangFileFacts> {
    crate::codebase::lang_frontends::django_routes::project(root, file, &map.files, |path| {
        !options.test_filter.as_ref().is_some_and(|filter| filter.is_match(root, path))
    })
}
