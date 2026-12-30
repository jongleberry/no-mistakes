
/// Drop discovered `*_test.dart` files proven not to be runnable suites:
/// library code of their owning package — inside the package's own top-level
/// `lib/` — whose source declares no top-level `main`. The owning package is
/// the longest configured `tests.dart.packages` root containing the file, or
/// the nearest ancestor directory with a `pubspec.yaml` when none is
/// configured. A file that cannot be read stays discovered, because a missed
/// test is worse than an extra one.
pub(crate) fn retain_proven_dart_suites(
    root: &std::path::Path,
    config: &NoMistakesConfig,
    sources: &crate::codebase::ts_source::SourceStore,
    inventory: &[std::path::PathBuf],
    discovered: &mut types::DiscoveredTests,
) {
    let manifest_dirs =
        crate::codebase::dependencies::package_manifest_dirs(root, inventory, &["pubspec.yaml"]);
    let configured = &config.tests.dart.packages;
    let removed: std::collections::BTreeSet<PathBuf> = discovered
        .tests
        .iter()
        .filter(|path| {
            let rel = crate::codebase::ts_source::relative_slash_path(root, path);
            if !crate::codebase::dependencies::in_owning_package_lib(
                &rel,
                configured,
                &manifest_dirs,
            ) {
                return false;
            }
            let source =
                crate::codebase::lang_frontends::source_text::read_frontend_source(path, sources)
                    .ok();
            crate::codebase::dependencies::dart_proven_non_suite(
                &rel,
                configured,
                &manifest_dirs,
                source.as_deref(),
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
