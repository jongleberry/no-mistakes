/// Collect `HttpCall` edges: files that make literal HTTP calls to paths that
/// match a backend route definition.
///
/// Route defs and prefixes come from `http-route-static-paths`,
/// `http-call-static-paths`, or legacy `route-consistency` options; calls are
/// `.<verb>(literal)` or `fetch(literal)` under a configured prefix.
#[expect(clippy::too_many_arguments, reason = "Borrowed graph pass inputs")]
fn collect_http_call_edges(
    root: &Path,
    facts: Option<&dyn TsFactLookup>,
    files: &[(PathBuf, String)],
    graph_files: &[PathBuf],
    all_files: &[PathBuf],
    config_options: Option<&GraphConfigOptions>,
    sources: &SourceStore,
    interner: &PathInterner,
) -> Vec<Edge> {
    let Some(config_options) = config_options else {
        return vec![];
    };
    let backend_prefixes = resolved_backend_prefixes(config_options);
    if backend_prefixes.is_empty() {
        return vec![];
    }

    let mut route_defs = match (
        resolved_backend_pattern(config_options),
        resolved_backend_register_object(config_options),
    ) {
        (Some(backend_pattern), Some(register_object)) => compile_graph_glob(&backend_pattern)
            .map(|gs| {
                collect_backend_routes_from_graph_inputs(
                    root,
                    all_files,
                    &register_object,
                    &gs,
                    facts,
                    config_options.test_filter.as_ref(),
                )
            })
            .unwrap_or_default(),
        _ => Vec::new(),
    };
    route_defs.extend(collect_next_route_handler_defs(
        root,
        all_files,
        config_options,
    ));
    if route_defs.is_empty() {
        return vec![];
    }
    let prefix_strs: Vec<&str> = backend_prefixes.iter().map(String::as_str).collect();
    use crate::codebase::ts_http_calls::extract_http_calls;
    let mut edges: Vec<Edge> = if let Some(facts) = facts {
        graph_files
            .par_iter()
            .filter_map(|caller| {
                facts
                    .get_ts_facts(caller)
                    .map(|file_facts| (caller.as_path(), file_facts.http_calls.as_slice()))
            })
            .flat_map_iter(|(caller, calls)| {
                http_edges_for_calls(caller, calls, &route_defs, interner)
            })
            .collect()
    } else {
        files
            .par_iter()
            .flat_map_iter(|(caller, source)| {
                let calls = extract_http_calls(source, &prefix_strs);
                http_edges_for_calls(caller, &calls, &route_defs, interner)
            })
            .collect()
    };
    edges.extend(collect_dart_http_call_edges(
        root,
        all_files,
        config_options,
        &route_defs,
        sources,
        interner,
    ));
    edges
}

include!("edge_dart_http.rs");

fn collect_next_route_handler_defs(
    root: &Path,
    all_files: &[PathBuf],
    config_options: &GraphConfigOptions,
) -> Vec<(PathBuf, String)> {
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
        .filter_map(|path| {
            let rel = path.strip_prefix(&frontend_root).ok()?;
            Some((path.clone(), next_route_handler_pattern(rel)))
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
    route_defs: &[(PathBuf, String)],
    interner: &PathInterner,
) -> Vec<Edge> {
    use crate::codebase::ts_routes::matcher;

    let mut edges = Vec::new();
    for call in calls {
        for (def_file, def_pattern) in route_defs {
            if def_file != caller && matcher::matches(&call.path, def_pattern) {
                edges.push((
                    NodeId::file_in(interner, caller),
                    NodeId::file_in(interner, def_file.clone()),
                    EdgeKind::HttpCall,
                ));
            }
        }
    }
    edges
}

/// Collect `ProcessSpawn` edges from any file that spawns another via
/// `spawn`/`exec`/`execFile`/`fork` or Playwright `webServer.command`.
///
/// String-literal and template-literal (quasis concatenated) commands are
/// resolved; dynamic expressions are silently skipped.
fn collect_process_spawn_edges(
    root: &Path,
    facts: Option<&dyn TsFactLookup>,
    files: &[(PathBuf, String)],
    graph_files: &GraphFiles,
    interner: &PathInterner,
) -> Vec<Edge> {
    use crate::codebase::ts_process_spawn::extract_spawn_edges_from_visible;

    let links = graph_files.linked_inputs.as_ref();
    let visible_files: &dyn VisiblePathLookup = graph_files;
    let edge = |e: &crate::codebase::ts_process_spawn::SpawnEdge| {
        let targets = links.map(|links| links.descendant_targets(&e.entry)).unwrap_or_default();
        let entries = if targets.is_empty() { vec![e.entry.clone()] } else { targets };
        entries.into_iter().filter(|entry| visible_files.contains_visible(entry)).map(|entry| (
            NodeId::file_in(interner, e.spawner.clone()),
            NodeId::file_in(interner, entry),
            EdgeKind::ProcessSpawn,
        )).collect::<Vec<_>>()
    };
    if let Some(facts) = facts {
        return graph_files.indexable().par_iter()
            .filter_map(|path| facts.get_ts_facts(path))
            .flat_map_iter(|facts| facts.process_spawns.iter().flat_map(edge))
            .collect();
    }
    let linked = links.map(|inputs| LinkedVisible {
        ordinary: visible_files.normalized_visible(),
        inputs: inputs.clone(),
    });
    let lookup = linked.as_ref().map_or(visible_files, |lookup| lookup as _);
    files.par_iter().flat_map_iter(|(spawner, source)| {
        extract_spawn_edges_from_visible(source, spawner, root, lookup)
            .iter().flat_map(edge).collect::<Vec<_>>()
    }).collect()
}

// ── Filter spec ──────────────────────────────────────────────────────────────
