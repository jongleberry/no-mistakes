fn configured_clients(
    inputs: &ClientRelationshipInputs<'_>,
    routes: &[ServerRoute],
    diagnostics: &mut Vec<Diagnostic>,
    relationships: &mut Vec<RelationshipEdge>,
    calls: &mut std::collections::BTreeMap<RelationshipEdge, Vec<super::HttpCallSite>>,
    uncertain_edges: &mut std::collections::BTreeMap<RelationshipEdge, bool>,
) {
    use crate::codebase::lang_frontends::is_method_match_uncertain;
    use crate::codebase::ts_routes::matcher::{match_certainty, MatchCertainty};
    use crate::codebase::ts_source::facts::domain::ProjectHttpCall;
    let prepared = inputs.analysis;
    let index =
        std::cell::LazyCell::new(|| super::http_index::HttpIndex::new(&prepared.root, routes));
    for ClientSource {
        path,
        playwright_only,
    } in inputs.source_paths
    {
        if *playwright_only {
            continue;
        }
        let Some(facts) = prepared.facts.get(path) else {
            continue;
        };
        for call in &facts.project_http_calls {
            match call {
                ProjectHttpCall::Skipped(skipped) => diagnostics.push(Diagnostic {
                    severity: Severity::Warning,
                    file: relative_string(&prepared.root, path),
                    line: skipped.line,
                    affected_files: Default::default(),
                    message: format!(
                        "{}{:?}). Caller results may be incomplete. Use a static root-relative URL.",
                        Diagnostic::CONFIGURED_HELPER_PREFIX,
                        skipped.reason
                    ),
                }),
                ProjectHttpCall::Route { line, method, path: url, .. } => {
                    for target in index.targets(method, url).filter(|target| target.file != *path) {
                        let edge = RelationshipEdge {
                            from: RelationshipNode::File(path.clone()),
                            to: RelationshipNode::Route(target.route.route.clone()),
                            kind: EdgeKind::ClientCall,
                        };
                        let is_uncertain = is_method_match_uncertain(Some(method), &target.route.method)
                            || target.route.matching_sources().any(|src| {
                                let pat = crate::server_routes::normalize::normalize_route_for_matching(src);
                                match_certainty(url, &pat) == Some(MatchCertainty::Uncertain)
                            });
                        uncertain_edges
                            .entry(edge.clone())
                            .and_modify(|u| *u &= is_uncertain)
                            .or_insert(is_uncertain);
                        calls.entry(edge).or_default().push(super::HttpCallSite {
                            line: *line,
                            method: method.clone(),
                            path: url.clone(),
                        });
                    }
                }
            }
        }
    }
    for (edge, sites) in calls {
        sites.sort();
        sites.dedup();
        relationships.push(edge.clone());
    }
}
