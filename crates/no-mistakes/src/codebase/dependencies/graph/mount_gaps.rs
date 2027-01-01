// Prefix gaps can hide a client even when the unmounted path is known.
// Keep the possible matches out of both the graph and the test selection.
fn mount_gaps(
    root: &Path,
    options: &GraphConfigOptions,
    facts: &crate::codebase::lang_frontends::CollectedLangFacts,
) -> Vec<crate::server_routes::Diagnostic> {
    use crate::codebase::lang_frontends::{methods_compatible, normalize_route_pattern};
    use crate::codebase::ts_source::relative_slash_path;
    use crate::server_routes::{Diagnostic, Severity};
    let allowed = |path: &Path| {
        route_file_allowed(root, path, options)
            && !options
                .test_filter
                .as_ref()
                .is_some_and(|filter| filter.is_match(root, path))
    };
    let mut gaps = Vec::new();
    let clients = std::cell::LazyCell::new(|| {
        crate::codebase::lang_frontends::each_lang_map(facts)
            .into_iter()
            .flat_map(|map| map.files.values())
            .filter(|file| !file.http_call_facts.is_empty())
            .collect::<Vec<_>>()
    });
    for (map, python) in [
        (&facts.go, false),
        (&facts.rust, false),
        (&facts.python, true),
    ] {
        for file in map.files.values() {
            if file.route_diagnostics.is_empty() || !allowed(&file.path) {
                continue;
            }
            for (line, message) in &file.route_diagnostics {
                if python && !message.contains("FastAPI") {
                    continue;
                }
                let source = relative_slash_path(root, &file.path);
                let mut affected_files = BTreeSet::from([source.clone()]);
                for relay in file.mount_relays.get(line).into_iter().flatten() {
                    if allowed(relay) {
                        affected_files.insert(relative_slash_path(root, relay));
                    }
                }
                for (handler, route) in file.mount_handlers.get(line).into_iter().flatten() {
                    if !allowed(handler) {
                        continue;
                    }
                    affected_files.insert(relative_slash_path(root, handler));
                    let pattern = normalize_route_pattern(&route.path);
                    for (path, calls) in &facts.python.python_mount_calls {
                        if calls.iter().any(|(method, url)| {
                            methods_compatible(method, &route.method, route.implicit_head)
                                && mount_suffix_matches(url, &pattern)
                        }) {
                            affected_files.insert(relative_slash_path(root, path));
                        }
                    }
                    for caller in clients.iter() {
                        if caller.http_call_facts.iter().any(|call| {
                            methods_compatible(&call.method, &route.method, route.implicit_head)
                                && mount_suffix_matches(&call.path, &pattern)
                        }) {
                            affected_files.insert(relative_slash_path(root, &caller.path));
                        }
                    }
                }
                gaps.push(Diagnostic {
                    severity: Severity::Warning,
                    file: source,
                    line: *line,
                    message: message.clone(),
                    affected_files,
                });
            }
        }
    }
    gaps.sort();
    gaps
}

fn mount_suffix_matches(path: &str, pattern: &str) -> bool {
    path.match_indices('/')
        .any(|(offset, _)| crate::codebase::ts_routes::matcher::matches(&path[offset..], pattern))
}
