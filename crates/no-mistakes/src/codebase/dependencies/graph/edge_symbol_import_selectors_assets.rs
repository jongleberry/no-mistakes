/// A relative specifier that names an existing non-code file imports no JS/TS
/// export. File discovery skips directories such as `build/`, so the file may
/// be absent from the graph universe while still being present on disk. A
/// missing file, a directory, a query suffix, or a code file stays unknown.
fn existing_asset(inputs: &ExportEdgeInputs<'_>, source: &str) -> bool {
    (source.starts_with("./") || source.starts_with("../"))
        && inputs.path.parent().is_some_and(|directory| {
            let candidate = crate::codebase::ts_resolver::normalize_path(&directory.join(source));
            !is_indexable(&candidate) && candidate.is_file()
        })
}

fn selector_has_local_candidate(
    resolver: &dyn ImportResolution,
    graph_files: &GraphFiles,
    source: &str,
    from: &Path,
) -> bool {
    resolver.matches_paths_alias(source, from)
        || resolver
            .resolution_candidates(source, from)
            .iter()
            .any(|path| graph_files.visible_path(path).is_some() || path.is_file())
}
