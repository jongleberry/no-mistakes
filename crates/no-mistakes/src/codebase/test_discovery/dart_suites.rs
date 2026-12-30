/// The nearest configured root or visible pubspec.yaml owns the file.
/// Keep uncertain suites, including unreadable and incomplete libraries.
fn retain_proven_dart_suites(
    request: DiscoveryRequest<'_>,
    discovered: &mut types::DiscoveredTests,
) {
    let owned;
    let sources = match request.sources {
        Some(sources) => sources,
        None => {
            owned = crate::codebase::ts_source::VisiblePathSnapshot::from_paths(
                request.root,
                request.visible_paths,
            )
            .source_store_for(request.root);
            &owned
        }
    };
    let roots = crate::codebase::dependencies::dart_package_roots(
        request.root,
        &request.config.tests.dart.packages,
    );
    let removed: std::collections::BTreeSet<PathBuf> = discovered
        .tests
        .iter()
        .filter(|path| {
            let rel = crate::codebase::ts_source::relative_slash_path(request.root, path);
            crate::codebase::dependencies::dart_library_without_main(
                request.root,
                &rel,
                &roots,
                sources,
            )
        })
        .cloned()
        .collect();
    if removed.is_empty() {
        return;
    }
    discovered.tests.retain(|path| !removed.contains(path));
    discovered
        .targets_by_path
        .retain(|path, _| !removed.contains(path));
    discovered
        .matcher_fallback_projects_by_path
        .retain(|path, _| !removed.contains(path));
}
