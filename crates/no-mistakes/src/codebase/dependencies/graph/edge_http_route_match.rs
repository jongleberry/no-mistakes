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
    use crate::codebase::lang_frontends::call_method_matches_route;

    let mut edges = Vec::new();
    for call in calls {
        let (explicit_head, matched) = route_def_matches_call(
            route_defs,
            &call.path,
            call.method.as_deref(),
            recall_route_matching,
        );
        let mut eligible: Vec<_> = matched
            .into_iter()
            .map(|idx| &route_defs[idx])
            .filter(|def| {
                def.file != caller
                    && (recall_route_matching
                        || call_method_matches_route(
                            call.method.as_deref(),
                            &def.method,
                            def.implicit_head,
                            explicit_head,
                        ))
            })
            .collect();
        crate::codebase::ts_routes::matcher::prefer_plain_siblings(
            &call.path,
            &mut eligible,
            |def| &def.pattern,
        );
        for def in eligible {
            edges.push((
                NodeId::file_in(interner, caller),
                NodeId::file_in(interner, def.file.clone()),
                EdgeKind::HttpCall,
            ));
        }
    }
    edges
}
