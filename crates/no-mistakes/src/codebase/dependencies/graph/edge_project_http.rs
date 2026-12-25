fn collect_project_http_edges(
    root: &Path,
    files: &[PathBuf],
    facts: Option<&dyn TsFactLookup>,
    routes: &[crate::server_routes::ServerRoute],
    interner: &PathInterner,
    symbol_owners: bool,
) -> Vec<Edge> {
    use crate::codebase::ts_routes::matcher;

    let Some(facts) = facts.filter(|facts| {
        facts.covers_ts_fact_plan(TsFactPlan {
            project_http_calls: true,
            ..TsFactPlan::default()
        })
    }) else {
        return Vec::new();
    };
    let mut by_method: HashMap<String, ProjectHttpRoutes> = HashMap::new();
    for route in routes {
        let index = by_method
            .entry(route.method.to_ascii_uppercase())
            .or_default();
        for path in route.matching_sources() {
            let pattern = crate::server_routes::normalize::normalize_route_for_matching(path);
            let file = no_mistakes_invocation::RepoPath::resolve_os_path(root, &route.file);
            if pattern
                .split('/')
                .any(|part| part.starts_with(':') || matches!(part, "*" | "**"))
            {
                index.patterns.push((pattern, file));
            } else {
                index.exact.entry(pattern).or_default().push(file);
            }
        }
    }
    if by_method.is_empty() {
        return Vec::new();
    }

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
                let path = path.split(['?', '#']).next().unwrap_or(path);
                let path = if path == "/" {
                    path
                } else {
                    path.strip_suffix('/').unwrap_or(path)
                };
                let matching_indexes: Vec<&ProjectHttpRoutes> =
                    if method.eq_ignore_ascii_case("unknown") || method == "*" {
                        by_method.values().collect()
                    } else {
                        by_method
                            .get(method)
                            .into_iter()
                            .chain(by_method.get("ALL"))
                            .collect()
                    };
                for index in matching_indexes {
                    let exact = index.exact.get(path).into_iter().flatten();
                    let patterns = index.patterns.iter().filter_map(|(pattern, file)| {
                        matcher::matches(path, pattern).then_some(file)
                    });
                    for file in exact.chain(patterns).filter(|file| *file != caller) {
                        edges.push((
                            from.clone(),
                            NodeId::file_in(interner, file),
                            EdgeKind::HttpCall,
                        ));
                    }
                }
            }
            Some(edges)
        })
        .flatten()
        .collect()
}

#[derive(Default)]
struct ProjectHttpRoutes {
    exact: HashMap<String, Vec<PathBuf>>,
    patterns: Vec<(String, PathBuf)>,
}

/// True when `name` is declared in place with `export function` / `export const`.
fn exports_directly(file_facts: &crate::codebase::ts_source::facts::TsFileFacts, name: &str) -> bool {
    file_facts.symbols.as_ref().is_some_and(|symbols| {
        symbols.exports.iter().any(|export| {
            export.name == name
                && export.local.is_none()
                && matches!(export.kind, ExportKind::Function | ExportKind::Const)
        })
    })
}
