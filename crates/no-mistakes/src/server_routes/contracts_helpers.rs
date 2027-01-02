impl ServerContractsReport {
    pub fn warn_diagnostics(&self) {
        for diagnostic in &self.diagnostics {
            eprintln!(
                "warning: {}:{}: {}",
                diagnostic.file, diagnostic.line, diagnostic.message
            );
        }
    }
}

struct ClientContractCollector<'a> {
    endpoints: bool,
    root: &'a Path,
    patterns: &'a [(&'a ServerRoute, String)],
    client_refs: &'a mut Vec<ClientContractRef>,
    mismatches: &'a mut Vec<QueryParamMismatch>,
    unjudged: &'a mut Vec<UnjudgedContractRef>,
}

impl ClientContractCollector<'_> {
    fn push(&mut self, path: &Path, line: u32, pattern: &str, method: Option<&str>) {
        let Some(query_params) = query_params_from_pattern(pattern) else {
            if self.endpoints {
                self.endpoint_without_query(path, line, pattern, method);
            }
            return;
        };
        let route_path = path_without_query(pattern);
        let file = relative_string(self.root, path);
        let matched_route = if let Some(method) = method {
            let matched = matching_route(self.patterns, &route_path, method);
            if let Some(route) = matched.filter(|route| !has_unknown_query_keys(route)) {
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
                let has_wildcard_route = candidates.iter().any(|route| {
                    is_wildcard_method(&route.method) || has_unknown_query_keys(route)
                });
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

fn has_unknown_query_keys(route: &ServerRoute) -> bool {
    // Filesystem handlers may be re-exported. No query-key analysis is available.
    (is_wildcard_method(&route.method) || filesystem_endpoint(route))
        && route.query_params.is_empty()
}

fn matching_route<'a>(
    patterns: &[(&'a ServerRoute, String)],
    route_path: &str,
    method: &str,
) -> Option<&'a ServerRoute> {
    let registration = (0..=3).find_map(|target| {
        patterns.iter().find_map(|(route, pattern)| {
            (!filesystem_endpoint(route)
                && method_priority(route, method) == Some(target)
                && matcher::matches(route_path, pattern))
            .then_some(*route)
        })
    });
    let filesystem = matching_filesystem_route(patterns, route_path, method);
    match (registration, filesystem) {
        (Some(reg), Some(fs)) => {
            let fs_dynamic = filesystem_specificity(fs).iter().any(|&rank| rank > 0);
            if fs_dynamic || method_priority(reg, method) <= method_priority(fs, method) {
                Some(reg)
            } else {
                Some(fs)
            }
        }
        (Some(reg), None) => Some(reg),
        (None, Some(fs)) => Some(fs),
        (None, None) => None,
    }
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
