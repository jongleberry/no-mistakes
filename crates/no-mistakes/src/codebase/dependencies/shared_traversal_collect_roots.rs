pub fn explicit_existing_entry_files(
    args: &TraverseArgs,
    root: &Path,
    cwd: &Path,
) -> Vec<PathBuf> {
    args.files
        .iter()
        .enumerate()
        .filter_map(|(index, raw)| {
            let structured = args
                .file_entrypoints_are_structured
                .get(index)
                .copied()
                .unwrap_or(false);
            let raw_file = if structured {
                raw.clone()
            } else {
                parse_entrypoint(&raw.display().to_string()).0
            };
            let path = if raw_file.is_absolute() {
                raw_file
            } else {
                let from_root = crate::config::resolve(root, &raw_file);
                if from_root.exists() {
                    from_root
                } else {
                    cwd.join(raw_file)
                }
            };
            path.is_file()
                .then(|| crate::codebase::ts_resolver::normalize_path(&path))
        })
        .collect()
}

/// Report the broken nested configs behind the files this traversal read. A
/// dependency walk reads the files it reached. A dependents walk depends on
/// every importer: one that lost its aliases is missing, not reached.
fn record_held_configs(
    shared: &SharedTraversalContext,
    direction: Direction,
    entrypoints: &[Entrypoint],
    entries: &[graph::NodeEntry],
) {
    match direction {
        Direction::Deps => {
            let read = entrypoints
                .iter()
                .map(|entrypoint| entrypoint.file.as_path())
                .chain(entries.iter().filter_map(|entry| entry.node.as_file()));
            shared.tsconfig_catalog.record_held_configs(read.clone());
            shared.tsconfig_catalog.scope_scanned_ambiguities(read);
        }
        Direction::Dependents => shared
            .tsconfig_catalog
            .record_held_configs(shared.graph_files.indexable().iter().map(PathBuf::as_path)),
    }
}
