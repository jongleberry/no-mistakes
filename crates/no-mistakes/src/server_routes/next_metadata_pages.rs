pub(crate) fn collect_metadata_app_pages(
    apps: &[MetadataApp],
    files: &[PathBuf],
    read_mount: &impl Fn(&Path) -> Option<AppMount>,
) -> Vec<(PathBuf, String)> {
    use crate::codebase::ts_routes::defs_frontend;
    use crate::server_routes::normalize::join_paths_for_matching;

    let mut pages = Vec::new();
    for app in apps {
        let Ok(mount) = metadata_mount(app, files, read_mount) else {
            continue;
        };
        for (file, route) in
            defs_frontend::collect_frontend_routes_from_files(&app.route_root, files)
        {
            if file.strip_prefix(&app.route_root).is_ok_and(|relative| {
                !relative
                    .iter()
                    .any(|part| part.as_encoded_bytes().starts_with(b"_"))
                    && defs_frontend::intercepting_owner_dir(relative).is_none()
            }) {
                pages.push((file, join_paths_for_matching(&mount, &route)));
            }
        }
    }
    pages
}
