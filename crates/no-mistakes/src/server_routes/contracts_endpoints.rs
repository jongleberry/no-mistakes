// Contracts historically report query-bearing references. Include plain
// requests only when they match one of the new filesystem endpoints.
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
