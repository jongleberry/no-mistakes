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
    let mut by_method: HashMap<String, ProjectHttpRoutes> = HashMap::new();
    let mut implicit_head = ProjectHttpRoutes::default();
    for route in routes {
        by_method
            .entry(route.method.to_ascii_uppercase())
            .or_default()
            .insert(root, route);
        if route.method.eq_ignore_ascii_case("GET") && route.serves_head_for_get() {
            implicit_head.insert(root, route);
        }
    }
    if by_method.is_empty() && !projection.incomplete() {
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
                if projection.incomplete() {
                    projection.record_client(from.clone(), EdgeKind::HttpCall);
                }
                let path = path.split(['?', '#']).next().unwrap_or(path);
                let path = if path == "/" {
                    path
                } else {
                    path.strip_suffix('/').unwrap_or(path)
                };
                let explicit_head = method == "HEAD"
                    && by_method
                        .get("HEAD")
                        .is_some_and(|index| index.matches(path).next().is_some());
                let head_fallback = (method == "HEAD" && !explicit_head).then_some(&implicit_head);
                for index in by_method
                    .get(method)
                    .into_iter()
                    .chain(by_method.get("ALL"))
                    .chain(head_fallback)
                {
                    for file in index.matches(path).filter(|file| *file != caller) {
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

impl ProjectHttpRoutes {
    fn insert(&mut self, root: &Path, route: &crate::server_routes::ServerRoute) {
        for path in route.matching_sources() {
            let pattern = crate::server_routes::normalize::normalize_route_for_matching(path);
            let file = no_mistakes_invocation::RepoPath::resolve_os_path(root, &route.file);
            if route.is_project_http_pattern(&pattern) {
                self.patterns.push((pattern, file));
            } else {
                self.exact.entry(pattern).or_default().push(file);
            }
        }
    }

    fn matches<'a>(&'a self, path: &'a str) -> impl Iterator<Item = &'a PathBuf> + 'a {
        let exact = self.exact.get(path).into_iter().flatten();
        let patterns = self.patterns.iter().filter_map(|(pattern, file)| {
            crate::codebase::ts_routes::matcher::matches(path, pattern).then_some(file)
        });
        exact.chain(patterns)
    }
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
