fn collect_project_http_edges(
    root: &Path,
    files: &[PathBuf],
    facts: Option<&dyn TsFactLookup>,
    routes: &[crate::server_routes::ServerRoute],
    projection: &RouteProjection,
    interner: &PathInterner,
    symbol_owners: bool,
) -> Vec<Edge> {
    let Some(facts) = facts.filter(|facts| {
        facts.covers_ts_fact_plan(TsFactPlan {
            project_http_calls: true,
            ..TsFactPlan::default()
        })
    }) else {
        return Vec::new();
    };
    if routes.is_empty() && !projection.incomplete() {
        return Vec::new();
    }
    let index = crate::server_routes::http_index::HttpIndex::new(root, routes);
    files
        .par_iter()
        .filter_map(|caller| {
            let file_facts = facts.get_ts_facts(caller)?;
            let calls = &file_facts.project_http_calls;
            if calls.is_empty() {
                return None;
            }
            let mut edges = Vec::new();
            for call in calls {
                let ProjectHttpCall::Route {
                    method,
                    path,
                    owner,
                    ..
                } = call
                else {
                    continue;
                };
                let from = owner
                    .as_deref()
                    .filter(|owner| symbol_owners && exports_directly(file_facts, owner))
                    .map_or_else(
                        || NodeId::file_in(interner, caller),
                        |owner| NodeId::symbol_in(interner, caller, owner),
                    );
                if projection.incomplete() {
                    projection.record_client(from.clone(), EdgeKind::HttpCall);
                }
                for target in index
                    .targets(method, path)
                    .filter(|target| target.file != *caller)
                {
                    let to = NodeId::file_in(interner, &target.file);
                    let uncertain = crate::codebase::lang_frontends::is_method_match_uncertain(
                        Some(method),
                        &target.route.method,
                    ) || target.route.matching_sources().any(|src| {
                        let pat =
                            crate::server_routes::normalize::normalize_route_for_matching(src);
                        crate::codebase::ts_routes::matcher::match_certainty(path, &pat)
                            == Some(crate::codebase::ts_routes::matcher::MatchCertainty::Uncertain)
                    });
                    projection.record_edge_certainty(&from, &to, EdgeKind::HttpCall, uncertain);
                    edges.push((from.clone(), to, EdgeKind::HttpCall));
                }
            }
            Some(edges)
        })
        .flatten()
        .collect()
}

/// True when `name` is declared in place with `export function` / `export const`.
fn exports_directly(
    file_facts: &crate::codebase::ts_source::facts::TsFileFacts,
    name: &str,
) -> bool {
    file_facts.symbols.as_ref().is_some_and(|symbols| {
        symbols.exports.iter().any(|export| {
            export.name == name
                && export.local.is_none()
                && matches!(export.kind, ExportKind::Function | ExportKind::Const)
        })
    })
}
