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
    for (path, file_facts) in facts
        .iter()
        .filter(|(_, file)| !file.client_calls.is_empty())
    {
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
            relationships.extend(patterns.iter().filter_map(
                |(route, method, pattern, implicit_head)| {
                    let explicit_head = !head_shapes.is_empty()
                        && head_shapes
                            .contains(&crate::codebase::dependencies::graph::route_shape(pattern));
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
                },
            ));
        }
    }
    relationships
}
