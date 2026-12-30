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
    fn extension(path: &Path) -> Option<&str> {
        path.extension().and_then(|value| value.to_str())
    }
    fn native_route_file(source: &Path, candidate: &Path) -> bool {
        match extension(source) {
            Some("py" | "pyi") => matches!(extension(candidate), Some("py" | "pyi")),
            Some("go") => extension(candidate) == Some("go"),
            Some("rs") => extension(candidate) == Some("rs"),
            Some("java") => extension(candidate) == Some("java"),
            Some("kt" | "kts") => matches!(extension(candidate), Some("kt" | "kts")),
            Some("php" | "yaml" | "yml") => extension(candidate) == Some("php"),
            _ => false,
        }
    }
    let mut gaps = Vec::new();
    let clients = std::cell::LazyCell::new(|| {
        crate::codebase::lang_frontends::each_lang_map(facts)
            .into_iter()
            .flat_map(|map| map.files.values())
            .filter(|file| !file.http_call_facts.is_empty())
            .collect::<Vec<_>>()
    });
    for (map, python, controller) in [
        (&facts.go, false, false),
        (&facts.rust, false, false),
        (&facts.python, true, false),
        (&facts.java, false, true),
        (&facts.kotlin, false, true),
        (&facts.php, false, true),
    ] {
        for file in map.files.values() {
            if file.route_diagnostics.is_empty() || !allowed(&file.path) {
                continue;
            }
            for (line, message) in &file.route_diagnostics {
                if python && !message.contains("FastAPI") {
                    continue;
                }
                let inheritance = message.contains("Symfony controller parent or trait");
                let controller_message = inheritance
                    || message.contains("mapping path")
                    || message.contains("route loader prefix")
                    || message.contains("Cannot parse Symfony routes")
                    || message.contains("Symfony route path");
                if controller
                    && (!controller_message
                        || (!inheritance && !file.mount_handlers.contains_key(line)))
                {
                    continue;
                }
                let source = relative_slash_path(root, &file.path);
                let mut affected_files = BTreeSet::new();
                if !controller || inheritance {
                    affected_files.insert(source.clone());
                }
                for (handler, route) in file.mount_handlers.get(line).into_iter().flatten() {
                    if !allowed(handler) {
                        continue;
                    }
                    affected_files.insert(relative_slash_path(root, handler));
                    let pattern = normalize_route_pattern(&route.path);
                    for (path, calls) in &facts.python.python_mount_calls {
                        if !native_route_file(&file.path, path) {
                            continue;
                        }
                        if calls.iter().any(|(method, url)| {
                            methods_compatible(method, &route.method, route.implicit_head)
                                && mount_suffix_matches(url, &pattern)
                        }) {
                            affected_files.insert(relative_slash_path(root, path));
                        }
                    }
                    for caller in clients.iter() {
                        if !native_route_file(&file.path, &caller.path) {
                            continue;
                        }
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
