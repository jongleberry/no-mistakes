// Contracts report query-bearing references. Include plain requests only when
// they match a filesystem endpoint.
fn filesystem_endpoint(route: &ServerRoute) -> bool {
    matches!(
        route.framework,
        super::Framework::Astro | super::Framework::SvelteKit
    )
}

fn filesystem_specificity(route: &ServerRoute) -> Vec<u8> {
    route
        .route
        .trim_matches('/')
        .split('/')
        .filter(|part| !part.is_empty())
        .map(|part| match part {
            "**" => 5,
            _ if part.contains("**") => 4,
            _ if part.starts_with(':') && part.ends_with('?') => 3,
            "*" => 2,
            _ if part.contains('*') => 1,
            _ => 0,
        })
        .collect()
}

fn endpoint_sort_key(route: &ServerRoute) -> (bool, Vec<u8>) {
    if !filesystem_endpoint(route) {
        return (false, Vec::new());
    }
    let spec = filesystem_specificity(route);
    let is_dynamic = spec.iter().any(|&rank| rank > 0);
    if is_dynamic {
        (true, spec)
    } else {
        (false, Vec::new())
    }
}

fn method_priority(route: &ServerRoute, method: &str) -> Option<u8> {
    if route.method.eq_ignore_ascii_case(method) {
        Some(0)
    } else if method.eq_ignore_ascii_case("head")
        && route.serves_head_for_get()
        && route.method.eq_ignore_ascii_case("get")
    {
        Some(1)
    } else if route.method.eq_ignore_ascii_case("all") {
        Some(2)
    } else if route.method == "*" {
        Some(3)
    } else {
        None
    }
}

fn matching_filesystem_route<'a>(
    patterns: &[(&'a ServerRoute, String)],
    route_path: &str,
    method: &str,
) -> Option<&'a ServerRoute> {
    let mut best: Option<(&'a ServerRoute, Vec<u8>, u8)> = None;
    for (route, pattern) in patterns {
        if !filesystem_endpoint(route) {
            continue;
        }
        let Some(prio) = method_priority(route, method) else {
            continue;
        };
        if !matcher::matches(route_path, pattern) {
            continue;
        }
        let spec = filesystem_specificity(route);
        let better = match &best {
            None => true,
            Some((_, best_spec, best_prio)) => (&spec, prio) < (best_spec, *best_prio),
        };
        if better {
            best = Some((*route, spec, prio));
        }
    }
    best.map(|(route, _, _)| route)
}

impl ClientContractCollector<'_> {
    fn endpoint_without_query(
        &mut self,
        path: &Path,
        line: u32,
        pattern: &str,
        method: Option<&str>,
    ) {
        let route = path_without_query(pattern);
        let matched = match method {
            Some(method) => matching_route(self.patterns, &route, method),
            None => self
                .patterns
                .iter()
                .find_map(|(site, pattern)| matcher::matches(&route, pattern).then_some(*site)),
        };
        if let Some(site) = matched.filter(|site| filesystem_endpoint(site)) {
            self.client_refs.push(ClientContractRef {
                file: relative_string(self.root, path),
                line,
                route,
                query_params: Vec::new(),
                matched_route: Some(site.route.clone()),
            });
        }
    }
}

fn sort_contract_outputs(
    routes: &mut [RouteContract],
    client_refs: &mut [ClientContractRef],
    mismatches: &mut [QueryParamMismatch],
    unjudged: &mut [UnjudgedContractRef],
) {
    routes.sort_by(|a, b| (&a.route, &a.method, &a.file).cmp(&(&b.route, &b.method, &b.file)));
    client_refs.sort_by(|a, b| (&a.file, a.line, &a.route).cmp(&(&b.file, b.line, &b.route)));
    mismatches.sort_by(|a, b| (&a.file, a.line, &a.route).cmp(&(&b.file, b.line, &b.route)));
    unjudged.sort_by(|a, b| {
        (&a.file, a.line, &a.route, &a.query_params).cmp(&(
            &b.file,
            b.line,
            &b.route,
            &b.query_params,
        ))
    });
}
