struct ClientContractCollector<'a> {
    root: &'a Path,
    patterns: &'a [(&'a ServerRoute, String)],
    client_refs: &'a mut Vec<ClientContractRef>,
    mismatches: &'a mut Vec<QueryParamMismatch>,
    unjudged: &'a mut Vec<UnjudgedContractRef>,
}

impl ClientContractCollector<'_> {
    fn push_helper(
        &mut self,
        path: &Path,
        call: &crate::codebase::ts_source::facts::domain::ProjectHttpCall,
    ) {
        if let crate::codebase::ts_source::facts::domain::ProjectHttpCall::Route {
            line,
            method,
            path: url,
            ..
        } = call
        {
            let known = (method != "unknown").then_some(method.as_str());
            self.push(path, *line as u32, url, known);
        }
    }

    fn push(&mut self, path: &Path, line: u32, pattern: &str, method: Option<&str>) {
        let Some(query_params) = query_params_from_pattern(pattern) else {
            return;
        };
        let route_path = path_without_query(pattern);
        let file = relative_string(self.root, path);
        let matched_route = if let Some(method) = method {
            let matched = matching_route(self.patterns, &route_path, method);
            if let Some(route) = matched.filter(|route| !is_unextracted_wildcard_route(route)) {
                let missing = missing_query_params(&query_params, &route.query_params);
                if !missing.is_empty() {
                    self.mismatches.push(QueryParamMismatch {
                        file: file.clone(),
                        line,
                        route: route_path.clone(),
                        matched_route: route.route.clone(),
                        missing_params: missing,
                    });
                }
            }
            matched.map(|route| route.route.clone())
        } else {
            let candidates = matching_routes(self.patterns, &route_path);
            if let Some(first) = candidates.first() {
                let has_wildcard_route = candidates
                    .iter()
                    .any(|route| is_wildcard_method(&route.method));
                let definitely_missing: Vec<String> = if has_wildcard_route {
                    Vec::new()
                } else {
                    query_params
                        .iter()
                        .filter(|param| {
                            candidates
                                .iter()
                                .all(|route| !route.query_params.iter().any(|p| p == *param))
                        })
                        .cloned()
                        .collect()
                };
                if !definitely_missing.is_empty() {
                    self.mismatches.push(QueryParamMismatch {
                        file: file.clone(),
                        line,
                        route: route_path.clone(),
                        matched_route: first.route.clone(),
                        missing_params: definitely_missing,
                    });
                }
                let method_dependent: Vec<String> = query_params
                    .iter()
                    .filter(|param| {
                        let any_reads = candidates
                            .iter()
                            .any(|route| route.query_params.iter().any(|p| p == *param));
                        let any_missing = candidates
                            .iter()
                            .any(|route| !route.query_params.iter().any(|p| p == *param));
                        if has_wildcard_route {
                            any_missing
                        } else {
                            any_reads && any_missing
                        }
                    })
                    .cloned()
                    .collect();
                if !method_dependent.is_empty() {
                    self.unjudged.push(UnjudgedContractRef {
                        file: file.clone(),
                        line,
                        route: route_path.clone(),
                        query_params: method_dependent,
                        reason: "unknown-fetch-method".to_string(),
                    });
                }
            }
            candidates.first().map(|route| route.route.clone())
        };
        self.client_refs.push(ClientContractRef {
            file,
            line,
            route: route_path,
            query_params,
            matched_route,
        });
    }
}

fn is_wildcard_method(method: &str) -> bool {
    method.eq_ignore_ascii_case("all") || method == "*"
}

fn is_unextracted_wildcard_route(route: &ServerRoute) -> bool {
    is_wildcard_method(&route.method) && route.query_params.is_empty()
}

fn matching_route<'a>(
    patterns: &[(&'a ServerRoute, String)],
    route_path: &str,
    method: &str,
) -> Option<&'a ServerRoute> {
    patterns
        .iter()
        .find_map(|(route, pattern)| {
            (route.method.eq_ignore_ascii_case(method) && matcher::matches(route_path, pattern))
                .then_some(*route)
        })
        .or_else(|| {
            method.eq_ignore_ascii_case("head").then(|| {
                patterns.iter().find_map(|(route, pattern)| {
                    (route.serves_head_for_get()
                        && route.method.eq_ignore_ascii_case("get")
                        && matcher::matches(route_path, pattern))
                    .then_some(*route)
                })
            })?
        })
        .or_else(|| {
            patterns.iter().find_map(|(route, pattern)| {
                (route.method.eq_ignore_ascii_case("all") && matcher::matches(route_path, pattern))
                    .then_some(*route)
            })
        })
        .or_else(|| {
            patterns.iter().find_map(|(route, pattern)| {
                (route.method == "*" && matcher::matches(route_path, pattern)).then_some(*route)
            })
        })
}

fn matching_routes<'a>(
    patterns: &[(&'a ServerRoute, String)],
    route_path: &str,
) -> Vec<&'a ServerRoute> {
    patterns
        .iter()
        .filter_map(|(route, pattern)| matcher::matches(route_path, pattern).then_some(*route))
        .collect()
}

fn missing_query_params(client: &[String], server: &[String]) -> Vec<String> {
    let server: BTreeSet<&str> = server.iter().map(String::as_str).collect();
    client
        .iter()
        .filter(|param| !server.contains(param.as_str()))
        .cloned()
        .collect()
}

fn query_params_from_pattern(pattern: &str) -> Option<Vec<String>> {
    let query = pattern.split_once('?')?.1.split('#').next().unwrap_or("");
    let mut params: BTreeSet<String> = BTreeSet::new();
    for pair in query.split('&') {
        let name = pair.split_once('=').map_or(pair, |(name, _)| name);
        if !name.is_empty() && !name.starts_with(':') {
            params.insert(name.to_string());
        }
    }
    (!params.is_empty()).then(|| params.into_iter().collect())
}

fn path_without_query(pattern: &str) -> String {
    pattern
        .split('?')
        .next()
        .unwrap_or(pattern)
        .split('#')
        .next()
        .unwrap_or(pattern)
        .to_string()
}
