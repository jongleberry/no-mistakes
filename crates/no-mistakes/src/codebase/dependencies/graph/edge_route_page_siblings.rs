// Without a route-consistency frontendRoot, only project pages that
// compete with a suffixed server route. Other pages stay out of scope.
fn add_page_siblings(
    defs: &mut Vec<RouteDef>,
    apps: &[crate::server_routes::next_metadata::MetadataApp],
    files: &[PathBuf],
    facts: Option<&dyn TsFactLookup>,
) {
    use crate::codebase::ts_routes::matcher::dynamic_route_variant;

    let stems: rustc_hash::FxHashSet<_> = defs
        .iter()
        .filter_map(|def| dynamic_route_variant(&def.pattern))
        .filter(|(_, suffix)| !suffix.is_empty())
        .map(|(stem, _)| stem.to_owned())
        .collect();
    if stems.is_empty() {
        return;
    }
    for (file, pattern) in
        crate::server_routes::next_metadata::collect_metadata_app_pages(apps, files, &|config| {
            let file = facts?.get_ts_facts(config)?;
            file.parse_error.is_none().then(|| file.next_mount.clone())
        })
    {
        if dynamic_route_variant(&pattern)
            .is_some_and(|(stem, suffix)| suffix.is_empty() && stems.contains(stem))
        {
            defs.push(RouteDef::page(file, pattern));
        }
    }
}
