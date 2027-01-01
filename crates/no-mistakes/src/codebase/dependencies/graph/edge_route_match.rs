#[derive(Debug, Clone, Eq, PartialEq, Ord, PartialOrd)]
struct RouteDef {
    file: PathBuf,
    pattern: String,
    method: String,
    implicit_head: bool,
}

impl RouteDef {
    fn wildcard(file: PathBuf, pattern: String) -> Self {
        Self {
            file,
            pattern,
            method: "*".to_string(),
            implicit_head: false,
        }
    }
}

fn expand_rewrites_typed(
    rewrites: &[crate::config::v2::schema::RewriteRule],
    real_routes: &[RouteDef],
) -> Vec<RouteDef> {
    if rewrites.is_empty() {
        return Vec::new();
    }
    let tuples: Vec<(PathBuf, String)> = real_routes
        .iter()
        .map(|route| (route.file.clone(), route.pattern.clone()))
        .collect();
    let by_key: HashMap<(PathBuf, String), Vec<(&str, bool)>> = real_routes.iter().fold(
        HashMap::new(),
        |mut acc, route| {
            acc.entry((route.file.clone(), route.pattern.clone()))
                .or_default()
                .push((route.method.as_str(), route.implicit_head));
            acc
        },
    );
    let expanded = crate::routes::rewrites::expand_rewrites_with_sources(rewrites, &tuples);
    let mut out = Vec::new();
    for (file, pattern, source_pattern) in expanded {
        if let Some(methods) = by_key.get(&(file.clone(), source_pattern)) {
            for (method, implicit_head) in methods {
                out.push(RouteDef {
                    file: file.clone(),
                    pattern: pattern.clone(),
                    method: (*method).to_string(),
                    implicit_head: *implicit_head,
                });
            }
        } else {
            out.push(RouteDef::wildcard(file, pattern));
        }
    }
    out
}

struct RouteMatchTarget<'a> {
    pattern_defs: &'a HashMap<String, Vec<&'a RouteDef>>,
    all_patterns: &'a [String],
    frontend_root: Option<&'a Path>,
    recall_route_matching: bool,
    interner: &'a PathInterner,
}

fn push_matching_typed_route_edges(
    edges: &mut Vec<Edge>,
    source: &Path,
    route_pattern: &str,
    call_method: Option<&str>,
    target: &RouteMatchTarget<'_>,
) {
    use crate::codebase::lang_frontends::call_method_matches_route;
    use crate::codebase::ts_routes::matcher;

    let matching_patterns: Vec<&str> = target
        .all_patterns
        .iter()
        .filter(|pattern| {
            if target.recall_route_matching {
                matcher::matches_for_test_plan(route_pattern, pattern)
            } else {
                matcher::matches(route_pattern, pattern)
            }
        })
        .map(String::as_str)
        .collect();
    if matching_patterns.is_empty() {
        return;
    }
    let explicit_head = !target.recall_route_matching
        && call_method.is_some_and(|m| m.eq_ignore_ascii_case("HEAD"))
        && matching_patterns.iter().any(|pattern| {
            target.pattern_defs.get(*pattern).is_some_and(|defs| {
                defs.iter()
                    .any(|def| def.method.eq_ignore_ascii_case("HEAD"))
            })
        });
    let mut matched = Vec::new();
    for pattern in matching_patterns {
        let Some(defs) = target.pattern_defs.get(pattern) else {
            continue;
        };
        for def in defs {
            if def.file == source
                || !route_ref_can_reach_target(source, &def.file, target.frontend_root)
            {
                continue;
            }
            if target.recall_route_matching
                || call_method_matches_route(
                    call_method,
                    &def.method,
                    def.implicit_head,
                    explicit_head,
                )
            {
                matched.push(*def);
            }
        }
    }
    matcher::prefer_plain_siblings(route_pattern, &mut matched, |def| &def.pattern);
    for def in matched {
        push_route_ref_edge(edges, source, &def.file, target.interner);
    }
}

fn project_server_typed_route_defs(
    root: &Path,
    routes: &[crate::server_routes::ServerRoute],
) -> Vec<RouteDef> {
    let mut defs: Vec<_> = routes
        .iter()
        .flat_map(|route| {
            let file = no_mistakes_invocation::RepoPath::resolve_os_path(root, &route.file);
            let implicit_head = route.serves_head_for_get();
            route
                .client_matching_patterns()
                .map(|pattern| RouteDef {
                    file: file.clone(),
                    pattern,
                    method: route.method.clone(),
                    implicit_head,
                })
                .collect::<Vec<_>>()
        })
        .collect();
    defs.sort();
    defs.dedup();
    defs
}

fn route_def_matches_call(
    route_defs: &[RouteDef],
    call_path: &str,
    call_method: Option<&str>,
    recall_route_matching: bool,
) -> (bool, Vec<usize>) {
    use crate::codebase::ts_routes::matcher;

    let mut matched_indices = Vec::new();
    let mut explicit_head = false;
    let is_head = !recall_route_matching
        && call_method.is_some_and(|m| m.eq_ignore_ascii_case("HEAD"));
    for (idx, def) in route_defs.iter().enumerate() {
        let path_ok = if recall_route_matching {
            matcher::matches_for_test_plan(call_path, &def.pattern)
        } else {
            matcher::matches(call_path, &def.pattern)
        };
        if path_ok {
            if is_head && def.method.eq_ignore_ascii_case("HEAD") {
                explicit_head = true;
            }
            matched_indices.push(idx);
        }
    }
    (explicit_head, matched_indices)
}
