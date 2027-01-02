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
            for def in collect_backend_typed_routes_from_graph_inputs(
                root,
                inputs.all_files,
                &register_object,
                &gs,
                inputs.ts_facts,
                config_options.test_filter.as_ref(),
            ) {
                route_defs.push((def.file, def.method, def.pattern, def.implicit_head));
            }
        }
    }
    if config_options.project_route_globset.is_some() || config_options.next_metadata_active {
        for route in inputs.route_projection.routes(project_route_def_inputs(
            root,
            inputs.all_files,
            inputs.tsconfig,
            inputs.tsconfig_catalog,
            inputs.ts_facts,
            inputs.session,
            config_options,
        )) {
            let file = no_mistakes_invocation::RepoPath::resolve_os_path(root, &route.file);
            let implicit_head = route.serves_head_for_get();
            for pattern in route.client_matching_patterns() {
                route_defs.push((file.clone(), route.method.clone(), pattern, implicit_head));
            }
        }
    }
    for def in collect_next_route_handler_defs(root, inputs.all_files, config_options, inputs.ts_facts) {
        route_defs.push((def.file, def.method, def.pattern, def.implicit_head));
    }
    route_defs.sort();
    route_defs.dedup();
    route_defs
}
