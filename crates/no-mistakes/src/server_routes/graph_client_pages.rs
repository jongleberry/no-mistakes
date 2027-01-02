fn collect_configured_page_patterns(analysis: &PreparedServerAnalysis) -> Vec<String> {
    use crate::codebase::ts_routes::defs_frontend;
    use crate::server_routes::{next_metadata::metadata_mount, normalize::join_paths_for_matching};

    let Some(config) = &analysis.config else {
        return Vec::new();
    };
    let mut pages = Vec::new();
    let apps = crate::server_routes::next_metadata::metadata_apps(
        &analysis.root,
        config,
        &analysis.source_files,
    );
    for app in &apps {
        let Ok(mount) = metadata_mount(app, &analysis.source_files, &|cfg| {
            let file = analysis.facts.get(cfg)?;
            file.parse_error.is_none().then(|| file.next_mount.clone())
        }) else {
            continue;
        };
        for (file, route) in defs_frontend::collect_frontend_routes_from_files(
            &app.route_root,
            &analysis.source_files,
        ) {
            if file.strip_prefix(&app.route_root).is_ok_and(|relative| {
                !relative
                    .iter()
                    .any(|part| part.as_encoded_bytes().starts_with(b"_"))
                    && defs_frontend::intercepting_owner_dir(relative).is_none()
            }) {
                pages.push(join_paths_for_matching(&mount, &route));
            }
        }
    }
    if let Some(frontend_root) = &config.tests.playwright.frontend_root {
        let abs = no_mistakes_invocation::RepoPath::resolve_os_path(&analysis.root, frontend_root);
        pages.extend(
            defs_frontend::collect_frontend_routes_from_files(&abs, &analysis.source_files)
                .into_iter()
                .map(|(_, route)| route),
        );
    }
    pages.sort();
    pages.dedup();
    pages
}
