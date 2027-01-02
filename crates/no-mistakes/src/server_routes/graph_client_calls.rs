/// Match configured client sources against route definitions already expanded
/// from server facts. This produces client -> route edges once; route reports
/// and related traversal only project the prepared index.
fn client_call_relationships(
    inputs: ClientRelationshipInputs<'_>,
    routes: &[ServerRoute],
    diagnostics: &mut Vec<Diagnostic>,
    uncertain_edges: &mut std::collections::BTreeMap<RelationshipEdge, bool>,
) -> Vec<RelationshipEdge> {
    use crate::codebase::lang_frontends::{call_method_matches_route, is_method_match_uncertain};
    use crate::codebase::ts_routes::matcher::{
        self, navigation_suppressed_by_certain_page, MatchCertainty,
    };
    use crate::codebase::ts_routes::refs::RouteRefKind;

    let page_patterns = collect_configured_page_patterns(inputs.analysis);
    let patterns: Vec<_> = routes
        .iter()
        .flat_map(|route| route.client_matching_patterns().map(move |pattern| (&route.route, route.method.as_str(), pattern, route.serves_head_for_get())))
        .collect();
    let has_pw_requests = inputs.source_paths.iter().any(|s| inputs.analysis.facts.get(&s.path).is_some_and(|f| !f.playwright_routes.requests.is_empty()));
    let pw_projects = if has_pw_requests {
        crate::codebase::dependencies::graph::load_playwright_projects_for_server(&inputs.analysis.root, inputs.analysis.config.as_ref(), &inputs.analysis.tsconfig, &inputs.analysis.session)
    } else {
        Default::default()
    };
    let mut relationships = Vec::new();
    for ClientSource { path, playwright_only } in inputs.source_paths {
        let Some(file_facts) = inputs.analysis.facts.get(path) else {
            continue;
        };
        let mut references: Vec<(String, Option<String>, RouteRefKind)> = Vec::new();
        if *playwright_only {
            references.extend(file_facts.playwright_routes.direct_refs.iter().map(|r| (r.pattern.clone(), r.method.clone(), RouteRefKind::Request)));
        } else {
            references.extend(file_facts.route_refs.iter().map(|r| (r.pattern.clone(), r.method.clone(), r.kind)));
            references.extend(crate::codebase::dependencies::graph::route_helper_ref_patterns_with_methods(
                path, file_facts, &inputs.analysis.facts, &inputs.analysis.client_relationships.resolver, &inputs.analysis.client_relationships.graph_files,
            ));
        }
        if !file_facts.playwright_routes.requests.is_empty() {
            let (resolved, warnings) = crate::codebase::dependencies::graph::resolved_playwright_route_refs(
                &inputs.analysis.root, path, file_facts, &inputs.analysis.facts, &inputs.analysis.client_relationships.resolver, &pw_projects,
            );
            references.extend(resolved.into_iter().map(|(pattern, method)| (pattern, method, RouteRefKind::Request)));
            diagnostics.extend(warnings.into_iter().map(|(line, failure)| Diagnostic {
                severity: Severity::Warning,
                file: relative_string(&inputs.analysis.root, path),
                affected_files: Default::default(),
                line: line as usize,
                message: failure.as_deref().unwrap_or("Cannot resolve Playwright request. Use a static method, URL and baseURL.").into(),
            }));
        }
        for (reference, method, kind) in references {
            let has_certain_page = kind == RouteRefKind::Navigation && page_patterns.iter().any(|page| matcher::match_certainty(&reference, page) == Some(MatchCertainty::Certain));
            let head_shapes: Vec<String> = if method.as_deref().is_some_and(|m| m.eq_ignore_ascii_case("HEAD")) {
                patterns.iter().filter(|(_, rm, pattern, _)| rm.eq_ignore_ascii_case("HEAD") && matcher::matches(&reference, pattern)).map(|(_, _, pattern, _)| crate::codebase::dependencies::graph::route_shape(pattern)).collect()
            } else { Vec::new() };
            relationships.extend(patterns.iter().filter_map(|(route, route_method, pattern, implicit_head)| {
                let explicit_head = !head_shapes.is_empty() && head_shapes.contains(&crate::codebase::dependencies::graph::route_shape(pattern));
                if !call_method_matches_route(method.as_deref(), route_method, *implicit_head, explicit_head) {
                    return None;
                }
                let certainty = matcher::match_certainty(&reference, pattern)?;
                if navigation_suppressed_by_certain_page(kind, has_certain_page, false, certainty) {
                    return None;
                }
                let is_uncertain = certainty == MatchCertainty::Uncertain || is_method_match_uncertain(method.as_deref(), route_method);
                let edge = RelationshipEdge { from: RelationshipNode::File(path.clone()), to: RelationshipNode::Route((*route).clone()), kind: EdgeKind::ClientCall };
                uncertain_edges.entry(edge.clone()).and_modify(|u| *u &= is_uncertain).or_insert(is_uncertain);
                Some(edge)
            }));
        }
    }
    relationships
}

pub(super) fn stored_client_call_relationships(
    facts: &FileFactsMap,
    native_calls: &HashMap<PathBuf, Vec<crate::codebase::lang_frontends::NativeHttpCallFact>>,
    routes: &[ServerRoute],
) -> Vec<RelationshipEdge> {
    use crate::codebase::lang_frontends::{call_method_matches_route, normalize_route_pattern};
    use crate::codebase::ts_routes::matcher;

    let has_legacy = facts.values().any(|file| !file.client_calls.is_empty());
    let has_native = native_calls.values().any(|calls| !calls.is_empty());
    if !has_legacy && !has_native {
        return Vec::new();
    }
    let patterns: Vec<_> = routes
        .iter()
        .flat_map(|route| {
            route.client_matching_patterns().map(move |pattern| {
                let pattern = if pattern.split('/').any(|segment| segment.starts_with('{')) {
                    normalize_route_pattern(&pattern)
                } else {
                    pattern
                };
                (
                    &route.route,
                    route.method.as_str(),
                    pattern,
                    route.serves_head_for_get(),
                )
            })
        })
        .collect();
    let mut relationships = Vec::new();
    for (path, file_facts) in facts.iter().filter(|(_, file)| !file.client_calls.is_empty()) {
        for reference in &file_facts.client_calls {
            relationships.extend(
                patterns
                    .iter()
                    .filter(|(_, _, pattern, _)| matcher::matches(reference, pattern))
                    .map(|(route, _, _, _)| RelationshipEdge {
                        from: RelationshipNode::File(path.clone()),
                        to: RelationshipNode::Route((*route).clone()),
                        kind: EdgeKind::ClientCall,
                    }),
            );
        }
    }
    for (path, calls) in native_calls {
        for call in calls {
            let head_shapes: Vec<String> = if call.method.eq_ignore_ascii_case("HEAD") {
                patterns
                    .iter()
                    .filter(|(_, method, pattern, _)| {
                        method.eq_ignore_ascii_case("HEAD") && matcher::matches(&call.path, pattern)
                    })
                    .map(|(_, _, pattern, _)| {
                        crate::codebase::dependencies::graph::route_shape(pattern)
                    })
                    .collect()
            } else {
                Vec::new()
            };
            relationships.extend(
                patterns
                    .iter()
                    .filter_map(|(route, method, pattern, implicit_head)| {
                        let explicit_head = !head_shapes.is_empty()
                            && head_shapes.contains(
                                &crate::codebase::dependencies::graph::route_shape(pattern),
                            );
                        if !call_method_matches_route(
                            Some(&call.method),
                            method,
                            *implicit_head,
                            explicit_head,
                        ) || !matcher::matches(&call.path, pattern)
                        {
                            return None;
                        }
                        Some(RelationshipEdge {
                            from: RelationshipNode::File(path.clone()),
                            to: RelationshipNode::Route((*route).clone()),
                            kind: EdgeKind::ClientCall,
                        })
                    }),
            );
        }
    }
    relationships
}
