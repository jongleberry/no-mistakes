fn expand_site(
    root: &Path,
    site: &RouteSite,
    facts: &FileFactsMap,
    mounts: &[crate::server_routes::mounts::ResolvedMount],
) -> Vec<ServerRoute> {
    if let Some(route) = filesystem::expand(root, site) {
        return vec![route];
    }
    prefixes_for(site, facts, mounts)
        .into_iter()
        .map(|prefix| {
            let mut paths = prefix.append(&site.raw_path);
            if (site.framework == crate::server_routes::types::Framework::Heuristic
                && site.path.contains("<uuid-ci:"))
                || (site.framework == crate::server_routes::types::Framework::TanstackStart
                    && site.path != site.raw_path)
            {
                let match_paths = prefix.append(&site.path);
                paths.matching = Some(match_paths.matching.unwrap_or(match_paths.reported));
            }
            ServerRoute {
                file: relative_string(root, &site.file),
                line: site.line,
                method: site.method.clone(),
                route: normalize_route(&paths.reported),
                raw_path: paths.reported,
                query_params: site.query_params.clone(),
                framework: site.framework,
                matching_paths: paths.matching.into_iter().collect(),
                implicit_head: site.implicit_head,
            }
        })
        .collect()
}
