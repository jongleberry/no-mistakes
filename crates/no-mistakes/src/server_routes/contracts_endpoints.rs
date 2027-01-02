// Contracts report query-bearing references. Include plain requests only when
// they match a filesystem endpoint.
fn filesystem_endpoint(route: &ServerRoute) -> bool {
    matches!(
        route.framework,
        super::Framework::Astro | super::Framework::SvelteKit
    )
}

const SPEC_STATIC: u8 = 0;
const SPEC_COMPOUND_PARAM: u8 = 1;
const SPEC_COMPOUND_REST: u8 = 2;
const SPEC_PARAM: u8 = 3;
const SPEC_END: u8 = 4;
const SPEC_OPTIONAL: u8 = 5;
const SPEC_REST: u8 = 6;

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
struct FilesystemSpecificity {
    primary: Vec<u8>,
    raw: Vec<u8>,
}

fn segment_rank(part: &str) -> u8 {
    match part {
        "**" => SPEC_REST,
        _ if part.contains("**") => SPEC_COMPOUND_REST,
        _ if part.starts_with(':') && part.ends_with('?') => SPEC_OPTIONAL,
        "*" => SPEC_PARAM,
        _ if part.contains('*') => SPEC_COMPOUND_PARAM,
        _ => SPEC_STATIC,
    }
}

fn is_dynamic_filesystem_route(route: &ServerRoute) -> bool {
    route
        .route
        .trim_matches('/')
        .split('/')
        .filter(|part| !part.is_empty())
        .any(|part| segment_rank(part) != SPEC_STATIC)
}

fn filesystem_specificity(route: &ServerRoute) -> FilesystemSpecificity {
    let mut raw: Vec<u8> = route
        .route
        .trim_matches('/')
        .split('/')
        .filter(|part| !part.is_empty())
        .map(segment_rank)
        .collect();
    // Match SvelteKit's split_route_id: drop non-trailing optional segments so
    // `[[a]]/[[b]]/about` ranks ahead of `[[a]]/[[b]]` while trailing optionals
    // still yield to shorter exact paths like `/docs`.
    let last = raw.len().saturating_sub(1);
    let mut primary: Vec<u8> = raw
        .iter()
        .enumerate()
        .filter(|&(index, &rank)| rank != SPEC_OPTIONAL || index == last)
        .map(|(_, &rank)| rank)
        .collect();
    // Place END between required segments (static, compound, param) and
    // omittable ones (optional, rest), so `/**/raw` beats `/**` while
    // `/docs` beats `/docs/**` and `/docs/:a?/:b?`.
    primary.push(SPEC_END);
    raw.push(SPEC_END);
    FilesystemSpecificity { primary, raw }
}

fn endpoint_sort_key(route: &ServerRoute) -> (bool, Option<FilesystemSpecificity>) {
    if !filesystem_endpoint(route) || !is_dynamic_filesystem_route(route) {
        return (false, None);
    }
    (true, Some(filesystem_specificity(route)))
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
    let mut best: Option<(&'a ServerRoute, FilesystemSpecificity, u8)> = None;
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
