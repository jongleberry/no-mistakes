fn collect_next_route_handler_defs(
    root: &Path,
    all_files: &[PathBuf],
    config_options: &GraphConfigOptions,
    facts: Option<&dyn TsFactLookup>,
) -> Vec<RouteDef> {
    let frontend_root = if !config_options.route.frontend_root.is_empty() {
        no_mistakes_invocation::RepoPath::resolve_os_path(root, &config_options.route.frontend_root)
    } else {
        return Vec::new();
    };

    all_files
        .par_iter()
        .filter(|path| path.starts_with(&frontend_root))
        .filter(|path| path.file_stem().and_then(|name| name.to_str()) == Some("route"))
        .filter(|path| {
            matches!(
                path.extension().and_then(|ext| ext.to_str()),
                Some("ts" | "tsx" | "js" | "jsx")
            )
        })
        .flat_map_iter(|path| {
            let Ok(rel) = path.strip_prefix(&frontend_root) else {
                return Vec::new();
            };
            let pattern = next_route_handler_pattern(rel);
            let methods = facts
                .and_then(|facts| facts.get_ts_facts(path))
                .and_then(|file_facts| file_facts.next_route_methods.as_deref());
            match methods {
                Some(methods) if !methods.is_empty() => methods
                    .iter()
                    .map(|method| RouteDef {
                        file: path.clone(),
                        pattern: pattern.clone(),
                        method: method.clone(),
                        implicit_head: method == "GET",
                        is_page: false,
                    })
                    .collect(),
                _ => vec![RouteDef::wildcard(path.clone(), pattern)],
            }
        })
        .collect()
}

fn next_route_handler_pattern(relative: &Path) -> String {
    let route_like = relative.with_file_name("page.tsx");
    crate::codebase::ts_routes::defs_frontend::path_to_route_pattern(&route_like)
}

fn http_edges_for_calls(
    caller: &Path,
    calls: &[crate::codebase::ts_http_calls::HttpCall],
    route_defs: &[RouteDef],
    interner: &PathInterner,
    recall_route_matching: bool,
) -> Vec<Edge> {
    let mut edges = Vec::new();
    for call in calls {
        for def in matching_http_routes(
            caller,
            &call.path,
            call.method.as_deref(),
            recall_route_matching,
            route_defs,
        ) {
            edges.push((
                NodeId::file_in(interner, caller),
                NodeId::file_in(interner, &def.file),
                EdgeKind::HttpCall,
            ));
        }
    }
    edges
}
