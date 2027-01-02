include!("edge_route_def_types.rs");

struct RouteMatchTarget<'a> {
    pattern_defs: &'a HashMap<String, Vec<&'a RouteDef>>,
    all_patterns: &'a [String],
    frontend_root: Option<&'a Path>,
    recall_route_matching: bool,
    interner: &'a PathInterner,
    route_projection: &'a RouteProjection,
}

fn push_matching_typed_route_edges(
    edges: &mut Vec<Edge>,
    source: &Path,
    route_pattern: &str,
    call_method: Option<&str>,
    kind: crate::codebase::ts_routes::refs::RouteRefKind,
    target: &RouteMatchTarget<'_>,
) {
    use crate::codebase::lang_frontends::is_method_match_uncertain;
    use crate::codebase::ts_routes::matcher::{match_certainty, MatchCertainty};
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
        kind,
        target.recall_route_matching,
        candidates,
    ) {
        let uncertain = is_method_match_uncertain(call_method, &def.method)
            || match_certainty(route_pattern, &def.pattern) == Some(MatchCertainty::Uncertain);
        let from = NodeId::file_in(target.interner, source);
        let to = NodeId::file_in(target.interner, &def.file);
        target
            .route_projection
            .record_edge_certainty(&from, &to, EdgeKind::RouteRef, uncertain);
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
                    is_page: false,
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
    select_route_targets(
        caller,
        path,
        method,
        crate::codebase::ts_routes::refs::RouteRefKind::Request,
        recall,
        candidates,
    )
}

fn select_route_targets<'a>(
    caller: &Path,
    path: &str,
    method: Option<&str>,
    kind: crate::codebase::ts_routes::refs::RouteRefKind,
    recall: bool,
    candidates: impl Iterator<Item = &'a RouteDef>,
) -> Vec<&'a RouteDef> {
    use crate::codebase::lang_frontends::http_evidence::{
        call_method_matches_route, is_wildcard_http_method,
    };
    use crate::codebase::ts_routes::matcher::{
        match_certainty, navigation_suppressed_by_certain_page, MatchCertainty,
    };

    let serves = |def: &RouteDef, explicit_head| {
        call_method_matches_route(method, &def.method, def.implicit_head, explicit_head)
    };
    let mut matches: Vec<_> = candidates
        .filter(|def| def.file != caller && (recall || serves(def, false)))
        .collect();

    if kind == crate::codebase::ts_routes::refs::RouteRefKind::Navigation {
        let has_certain_page = matches.iter().any(|def| {
            def.is_page && match_certainty(path, &def.pattern) == Some(MatchCertainty::Certain)
        });
        if has_certain_page {
            matches.retain(|def| {
                let certainty =
                    match_certainty(path, &def.pattern).unwrap_or(MatchCertainty::Certain);
                !navigation_suppressed_by_certain_page(kind, true, def.is_page, certainty)
            });
        }
    }

    // Keep possible matches for sibling routes; only collapse implicit HEAD
    // when an explicit HEAD route matches the same path.
    let Some(method) = method.filter(|verb| !is_wildcard_http_method(verb)) else {
        return matches;
    };
    if !recall && method.trim().eq_ignore_ascii_case("HEAD") && matches.len() > 1 {
        let heads: Vec<_> = matches
            .iter()
            .filter(|d| d.method.eq_ignore_ascii_case("HEAD"))
            .map(|d| route_shape(&d.pattern))
            .collect();
        if !heads.is_empty() {
            matches.retain(|d| {
                !d.method.eq_ignore_ascii_case("GET") || !heads.contains(&route_shape(&d.pattern))
            });
        }
    }
    matches
}

include!("edge_route_shape.rs");
