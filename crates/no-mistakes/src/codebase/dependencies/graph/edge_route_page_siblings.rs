// Without a route-consistency frontendRoot, only project pages that
// compete with a suffixed server route. Other pages stay out of scope.
fn add_page_siblings(
    defs: &mut Vec<RouteDef>,
    apps: &[crate::server_routes::next_metadata::MetadataApp],
    files: &[PathBuf],
    facts: Option<&dyn TsFactLookup>,
) {
    use crate::codebase::ts_routes::{defs_frontend, matcher::dynamic_route_variant};
    use crate::server_routes::{next_metadata::metadata_mount, normalize::join_paths_for_matching};

    let stems: rustc_hash::FxHashSet<_> = defs
        .iter()
        .filter_map(|def| dynamic_route_variant(&def.pattern))
        .filter(|(_, suffix)| !suffix.is_empty())
        .map(|(stem, _)| stem.to_owned())
        .collect();
    if stems.is_empty() {
        return;
    }
    for app in apps {
        let Ok(mount) = metadata_mount(app, files, &|config| {
            let file = facts?.get_ts_facts(config)?;
            file.parse_error.is_none().then(|| file.next_mount.clone())
        }) else {
            continue;
        };
        for (file, route) in
            defs_frontend::collect_frontend_routes_from_files(&app.route_root, files)
        {
            let pattern = join_paths_for_matching(&mount, &route);
            if dynamic_route_variant(&pattern)
                .is_some_and(|(stem, suffix)| suffix.is_empty() && stems.contains(stem))
                && file.strip_prefix(&app.route_root).is_ok_and(|relative| {
                    !relative
                        .iter()
                        .any(|part| part.as_encoded_bytes().starts_with(b"_"))
                        && defs_frontend::intercepting_owner_dir(relative).is_none()
                })
            {
                defs.push(RouteDef::wildcard(file, pattern));
            }
        }
    }
}
