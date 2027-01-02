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
    use crate::codebase::ts_routes::matcher::{self, MatchCertainty};

    let patterns: Vec<_> = routes
        .iter()
        .flat_map(|route| {
            route.client_matching_patterns().map(move |pattern| {
                (
                    &route.route,
                    route.method.as_str(),
                    pattern,
                    route.serves_head_for_get(),
                )
            })
        })
        .collect();
    let has_pw_requests = inputs.source_paths.iter().any(|source| {
        inputs.analysis.facts.get(&source.path).is_some_and(|f| !f.playwright_routes.requests.is_empty())
    });
    let pw_projects = if has_pw_requests {
        crate::codebase::dependencies::graph::load_playwright_projects_for_server(
            &inputs.analysis.root,
            inputs.analysis.config.as_ref(),
            &inputs.analysis.tsconfig,
            &inputs.analysis.session,
        )
    } else {
        Default::default()
    };
    let mut relationships = Vec::new();
    for ClientSource { path, playwright_only } in inputs.source_paths {
        let Some(file_facts) = inputs.analysis.facts.get(path) else {
            continue;
        };
        let mut references: Vec<(String, Option<String>)> = Vec::new();
        if *playwright_only {
            references.extend(
                file_facts
                    .playwright_routes
                    .direct_refs
                    .iter()
                    .map(|r| (r.pattern.clone(), r.method.clone())),
            );
        } else {
            references.extend(
                file_facts
                    .route_refs
                    .iter()
                    .map(|r| (r.pattern.clone(), r.method.clone())),
            );
            references.extend(
                crate::codebase::dependencies::graph::route_helper_ref_patterns_with_methods(
                    path,
                    file_facts,
                    &inputs.analysis.facts,
                    &inputs.analysis.client_relationships.resolver,
                    &inputs.analysis.client_relationships.graph_files,
                ),
            );
        }
        if !file_facts.playwright_routes.requests.is_empty() {
            let (resolved, warnings) =
                crate::codebase::dependencies::graph::resolved_playwright_route_refs(
                    &inputs.analysis.root,
                    path,
                    file_facts,
                    &inputs.analysis.facts,
                    &inputs.analysis.client_relationships.resolver,
                    &pw_projects,
                );
            references.extend(resolved);
            diagnostics.extend(warnings.into_iter().map(|(line, failure)| Diagnostic {
                severity: Severity::Warning,
                file: relative_string(&inputs.analysis.root, path),
                affected_files: Default::default(),
                line: line as usize,
                message: failure.as_deref().unwrap_or(
                    "Cannot resolve Playwright request. Use a static method, URL and baseURL.",
                ).into(),
            }));
        }
        for (reference, method) in references {
            let explicit_head = method
                .as_deref()
                .is_some_and(|m| m.eq_ignore_ascii_case("HEAD"))
                && patterns.iter().any(|(_, rm, pattern, _)| {
                    rm.eq_ignore_ascii_case("HEAD") && matcher::matches(&reference, pattern)
                });
            relationships.extend(
                patterns
                    .iter()
                    .filter_map(|(route, route_method, pattern, implicit_head)| {
                        if !call_method_matches_route(
                            method.as_deref(),
                            route_method,
                            *implicit_head,
                            explicit_head,
                        ) {
                            return None;
                        }
                        let certainty = matcher::match_certainty(&reference, pattern)?;
                        let is_uncertain = certainty == MatchCertainty::Uncertain || is_method_match_uncertain(method.as_deref(), route_method);
                        let edge = RelationshipEdge { from: RelationshipNode::File(path.clone()), to: RelationshipNode::Route((*route).clone()), kind: EdgeKind::ClientCall };
                        uncertain_edges.entry(edge.clone()).and_modify(|u| *u &= is_uncertain).or_insert(is_uncertain);
                        Some(edge)
                    }),
            );
        }
    }
    relationships
}

fn stored_client_call_relationships(
    facts: &FileFactsMap,
    native_calls: &HashMap<PathBuf, Vec<crate::codebase::lang_frontends::NativeHttpCallFact>>,
    routes: &[ServerRoute],
    uncertain_edges: &mut std::collections::BTreeMap<RelationshipEdge, bool>,
) -> Vec<RelationshipEdge> {
    use crate::codebase::lang_frontends::{call_method_matches_route, is_method_match_uncertain, normalize_route_pattern};
    use crate::codebase::ts_routes::matcher::{self, MatchCertainty};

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
            let explicit_head = call.method.eq_ignore_ascii_case("HEAD")
                && patterns.iter().any(|(_, method, pattern, _)| {
                    method.eq_ignore_ascii_case("HEAD") && matcher::matches(&call.path, pattern)
                });
            relationships.extend(
                patterns
                    .iter()
                    .filter_map(|(route, method, pattern, implicit_head)| {
                        if !call_method_matches_route(
                            Some(&call.method),
                            method,
                            *implicit_head,
                            explicit_head,
                        ) {
                            return None;
                        }
                        let certainty = matcher::match_certainty(&call.path, pattern)?;
                        let is_uncertain = certainty == MatchCertainty::Uncertain || is_method_match_uncertain(Some(&call.method), method);
                        let edge = RelationshipEdge { from: RelationshipNode::File(path.clone()), to: RelationshipNode::Route((*route).clone()), kind: EdgeKind::ClientCall };
                        uncertain_edges.entry(edge.clone()).and_modify(|u| *u &= is_uncertain).or_insert(is_uncertain);
                        Some(edge)
                    }),
            );
        }
    }
    relationships
}
