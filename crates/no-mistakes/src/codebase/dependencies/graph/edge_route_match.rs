#[derive(Debug, Clone, Eq, PartialEq, Ord, PartialOrd)]
struct RouteDef {
    file: PathBuf,
    pattern: String,
    method: String,
    implicit_head: bool,
}

impl RouteDef {
    fn page(file: PathBuf, pattern: String) -> Self {
        Self {
            file,
            pattern,
            method: "GET".into(),
            implicit_head: true,
        }
    }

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
    let by_key: HashMap<(PathBuf, String), Vec<(&str, bool)>> =
        real_routes.iter().fold(HashMap::new(), |mut acc, route| {
            acc.entry((route.file.clone(), route.pattern.clone()))
                .or_default()
                .push((route.method.as_str(), route.implicit_head));
            acc
        });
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
    let candidates = target
        .all_patterns
        .iter()
        .filter(|pattern| route_path_matches(route_pattern, pattern, target.recall_route_matching))
        .filter_map(|pattern| target.pattern_defs.get(pattern))
        .flatten()
        .copied()
        .filter(|def| route_ref_can_reach_target(source, &def.file, target.frontend_root));
    for def in select_route_targets(
        source,
        route_pattern,
        call_method,
        target.recall_route_matching,
        candidates,
    ) {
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

fn route_path_matches(path: &str, pattern: &str, recall: bool) -> bool {
    use crate::codebase::ts_routes::matcher;
    if recall {
        matcher::matches_for_test_plan(path, pattern)
    } else {
        matcher::matches(path, pattern)
    }
}

fn matching_http_routes<'a>(
    caller: &Path,
    path: &str,
    method: Option<&str>,
    recall: bool,
    routes: &'a [RouteDef],
) -> Vec<&'a RouteDef> {
    let candidates = routes
        .iter()
        .filter(|def| route_path_matches(path, &def.pattern, recall));
    select_route_targets(caller, path, method, recall, candidates)
}

fn select_route_targets<'a>(
    caller: &Path,
    path: &str,
    method: Option<&str>,
    recall: bool,
    candidates: impl Iterator<Item = &'a RouteDef>,
) -> Vec<&'a RouteDef> {
    use crate::codebase::lang_frontends::http_evidence::{
        call_method_matches_route, is_wildcard_http_method,
    };
    use crate::codebase::ts_routes::matcher;

    let serves = |def: &RouteDef, explicit_head| {
        call_method_matches_route(method, &def.method, def.implicit_head, explicit_head)
    };
    let mut matches: Vec<_> = candidates
        .filter(|def| def.file != caller && (recall || serves(def, false)))
        .collect();

    // Plans keep method alternatives, but only a proven match can hide a sibling.
    let Some(method) = method.filter(|verb| !is_wildcard_http_method(verb)) else {
        return matches;
    };
    let prefer_plain = |targets: &mut Vec<&RouteDef>, explicit_head: bool| {
        matcher::prefer_plain_siblings(
            path,
            targets,
            |def| &def.pattern,
            |def| {
                let verb = def.method.trim();
                !verb.is_empty()
                    && verb != "*"
                    && !verb.eq_ignore_ascii_case("UNKNOWN")
                    && serves(def, explicit_head)
            },
        );
    };
    // If a HEAD survives sibling preference, GET is no longer an implicit
    // handler. Plans keep GET as an alternative but it cannot hide siblings.
    let head = method.trim().eq_ignore_ascii_case("HEAD") && matches.len() > 1;
    if head {
        let mut provisional = matches.clone();
        prefer_plain(&mut provisional, false);
        if !provisional
            .iter()
            .any(|def| def.method.eq_ignore_ascii_case("HEAD"))
        {
            return provisional;
        }
        matches.retain(|def| recall || !def.method.eq_ignore_ascii_case("GET"));
    }
    prefer_plain(&mut matches, head);
    matches
}
