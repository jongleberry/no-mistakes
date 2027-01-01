fn configured_clients(
    inputs: &ClientRelationshipInputs<'_>,
    routes: &[ServerRoute],
    diagnostics: &mut Vec<Diagnostic>,
    relationships: &mut Vec<RelationshipEdge>,
    calls: &mut std::collections::BTreeMap<RelationshipEdge, Vec<super::HttpCallSite>>,
) {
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
