fn collect_configured_page_patterns(analysis: &PreparedServerAnalysis) -> Vec<String> {
    use crate::codebase::ts_routes::defs_frontend;

    let Some(config) = &analysis.config else {
        return Vec::new();
    };
    let apps = crate::server_routes::next_metadata::metadata_apps(
        &analysis.root,
        config,
        &analysis.source_files,
    );
    let mut pages: Vec<String> = crate::server_routes::next_metadata::collect_metadata_app_pages(
        &apps,
        &analysis.source_files,
        &|cfg| {
            let file = analysis.facts.get(cfg)?;
            file.parse_error.is_none().then(|| file.next_mount.clone())
        },
    )
    .into_iter()
    .map(|(_, pattern)| pattern)
    .collect();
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
