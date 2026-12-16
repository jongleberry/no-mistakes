impl SymbolIndex {
    fn build_index(
        resolver: &dyn ImportResolution,
        graph_files: &GraphFiles,
        facts: &dyn TsFactLookup,
        workspace: &crate::codebase::workspace_resolution::IndexedWorkspaceMap,
    ) -> Self {
        let source_buckets = graph_files
            .indexable()
            .par_iter()
            .fold(
                || (SourceBuckets::default(), SymbolIndexInterner::default()),
                |(mut buckets, mut intern), path| {
                    let Some((file, symbols)) = facts
                        .get_ts_facts(path)
                        .and_then(|file| file.symbols.as_ref().map(|symbols| (file, symbols)))
                    else {
                        return (buckets, intern);
                    };

                    let expected_entries = symbols.imports.len()
                        + symbols
                            .exports
                            .iter()
                            .filter(|exp| {
                                matches!(
                                    &exp.kind,
                                    crate::codebase::ts_symbols::ExportKind::ReExport { .. }
                                )
                            })
                            .count();
                    let importer = intern.path(path);

                    for target in file.imports.iter().filter_map(|import| {
                        redirected_file_import(import, path, workspace, resolver, graph_files)
                    }) {
                        buckets
                            .entry(intern.path(target))
                            .or_default()
                            .push(SourceBucketEntry::File(importer.clone()));
                    }

                    for ni in &symbols.imports {
                        if let Some(target) = resolver
                            .classify_import(
                                &ni.source,
                                path,
                                workspace,
                                graph_files,
                                import_kind_for_type_only(ni.is_type_only),
                            )
                            .preferred_path()
                            .and_then(|target| graph_files.visible_path(target))
                        {
                            insert_source_bucket_entry(
                                &mut buckets,
                                intern.path(target),
                                intern.string(&ni.imported),
                                (importer.clone(), intern.string(&ni.local), false),
                                expected_entries,
                            );
                        }
                    }
                    for exp in &symbols.exports {
                        if let crate::codebase::ts_symbols::ExportKind::ReExport {
                            source,
                            imported,
                        } = &exp.kind
                        {
                            if let Some(target) = resolver
                                .classify_import(
                                    source,
                                    path,
                                    workspace,
                                    graph_files,
                                    import_kind_for_type_only(exp.is_type_only),
                                )
                                .preferred_path()
                                .and_then(|target| graph_files.visible_path(target))
                            {
                                insert_source_bucket_entry(
                                    &mut buckets,
                                    intern.path(target),
                                    intern.string(imported),
                                    (importer.clone(), intern.string(&exp.name), true),
                                    expected_entries,
                                );
                            }
                        }
                    }
                    (buckets, intern)
                },
            )
            .reduce(
                || (SourceBuckets::default(), SymbolIndexInterner::default()),
                |(left, _), (right, _)| {
                    (
                        merge_source_buckets(left, right),
                        SymbolIndexInterner::default(),
                    )
                },
            )
            .0;

        Self::from_source_buckets(source_buckets)
    }
}

// Calls and side-effect imports have no named ESM binding. Only add file
// dependencies for redirects so unrelated reverse queries keep their scope.
fn redirected_file_import<'a>(
    import: &ExtractedImport,
    path: &Path,
    workspace: &crate::codebase::workspace_resolution::IndexedWorkspaceMap,
    resolver: &dyn ImportResolution,
    graph_files: &'a GraphFiles,
) -> Option<&'a Path> {
    let file_only = matches!(import.kind, ImportKind::Require | ImportKind::Dynamic)
        || (import.kind == ImportKind::Static && import.side_effect_only);
    if !file_only || import.computed || !import.specifier.starts_with('#') {
        return None;
    }
    let package = workspace.nearest_package(path)?;
    if !package.redirects_to_package(&import.specifier, import.kind.into()) {
        return None;
    }
    let resolved =
        resolver.classify_import(&import.specifier, path, workspace, graph_files, import.kind);
    graph_files.visible_path(resolved.preferred_path()?)
}
