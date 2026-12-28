/// Swift HTTP clients match typed route definitions collected from the
/// configured backend pattern, project server routes and Next.js route
/// handlers.
fn collect_swift_http_edges(
    route_def_inputs: SwiftRouteDefInputs<'_>,
    facts: &crate::codebase::swift::SwiftFactMap,
    edges: &mut Vec<Edge>,
    interner: &PathInterner,
) {
    let typed_routes = swift_typed_route_defs(&route_def_inputs);
    if typed_routes.is_empty() && !route_def_inputs.route_projection.incomplete() {
        return;
    }
    for file in facts.files.values() {
        if !file.http_call_facts.is_empty() || !file.endpoint_paths.is_empty() {
            route_def_inputs.route_projection.client(&file.path, EdgeKind::HttpCall);
        }
        if !file.http_call_facts.is_empty() {
            for call in &file.http_call_facts {
                for (def_file, def_method, def_pattern, implicit_head) in &typed_routes {
                    if def_file != &file.path
                        && crate::codebase::lang_frontends::methods_compatible(
                            &call.method,
                            def_method,
                            *implicit_head,
                        )
                        && crate::codebase::ts_routes::matcher::matches(&call.path, def_pattern)
                    {
                        edges.push((
                            NodeId::file_in(interner, file.path.as_path()),
                            NodeId::file_in(interner, def_file),
                            EdgeKind::HttpCall,
                        ));
                    }
                }
            }
        } else {
            for path in &file.endpoint_paths {
                for (def_file, _, def_pattern, _) in &typed_routes {
                    if def_file != &file.path
                        && crate::codebase::ts_routes::matcher::matches(path, def_pattern)
                    {
                        edges.push((
                            NodeId::file_in(interner, file.path.as_path()),
                            NodeId::file_in(interner, def_file),
                            EdgeKind::HttpCall,
                        ));
                    }
                }
            }
        }
    }
}

fn swift_typed_route_defs(inputs: &SwiftRouteDefInputs<'_>) -> Vec<(PathBuf, String, String, bool)> {
    let root = inputs.root;
    let config_options = inputs.config_options;
    let mut route_defs = Vec::new();
    if let (Some(backend_pattern), Some(register_object)) = (
        resolved_backend_pattern(config_options),
        resolved_backend_register_object(config_options),
    ) {
        if let Some(gs) = compile_graph_glob(&backend_pattern) {
            for (file, pattern) in collect_backend_routes_from_graph_inputs(
                root,
                inputs.all_files,
                &register_object,
                &gs,
                inputs.ts_facts,
                config_options.test_filter.as_ref(),
            ) {
                route_defs.push((file, "*".to_string(), pattern, false));
            }
        }
    }
    if let Some(route_globset) = config_options.project_route_globset.as_ref() {
        for route in inputs.route_projection.routes(ProjectRouteDefInputs {
            root,
            all_files: inputs.all_files,
            tsconfig: inputs.tsconfig,
            tsconfig_catalog: inputs.tsconfig_catalog,
            route_globset,
            facts: inputs.ts_facts,
            test_filter: config_options.test_filter.as_ref(),
            session: inputs.session,
        }) {
            let file = no_mistakes_invocation::RepoPath::resolve_os_path(root, &route.file);
            let implicit_head = route.serves_head_for_get();
            for pattern in route.client_matching_patterns() {
                route_defs.push((file.clone(), route.method.clone(), pattern, implicit_head));
            }
        }
    }
    for (file, pattern) in collect_next_route_handler_defs(root, inputs.all_files, config_options) {
        route_defs.push((file, "*".to_string(), pattern, false));
    }
    route_defs.sort();
    route_defs.dedup();
    route_defs
}
