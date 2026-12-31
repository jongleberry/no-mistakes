// The inventory sees tracked build output even when a resolver excludes it.
// Retain the entry the same manifest would select before the build.
fn unbuilt_entry(
    root: &Path,
    dir: &Path,
    package: &PackageJson,
    visible: &crate::fx::PathSet,
) -> Option<PathBuf> {
    let main = normalize_path(&dir.join(package.main.as_ref()?));
    let generated = |path: &Path| crate::codebase::ts_source::build_output_source(root, path);
    if package.exports.is_some() || !generated(&main) || !visible.contains(&main) {
        return None;
    }
    let source_field = |field: &Option<String>| {
        field
            .as_ref()
            .filter(|path| !generated(&dir.join(path)))
            .cloned()
    };
    let unbuilt = PackageJson {
        module: source_field(&package.module),
        types: source_field(&package.types),
        ..Default::default()
    };
    resolve_entry_with_visibility(dir, &unbuilt, Some(visible))
        .filter(|entry| !crate::codebase::ts_resolver::is_declaration_path(entry))
}
