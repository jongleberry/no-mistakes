impl SymbolIndex {
    fn build_index(
        root: &Path,
        tsconfig: &TsConfig,
        tsconfig_catalog: Option<&crate::codebase::ts_resolver::TsConfigCatalog>,
        resolver: &dyn ImportResolution,
        graph_files: &GraphFiles,
        facts: &dyn TsFactLookup,
        workspace: &crate::codebase::workspace_resolution::IndexedWorkspaceMap,
        created_require_workspace: &crate::codebase::workspace_resolution::IndexedWorkspaceMap,
    ) -> Self {
        let glob_inputs = GlobMatchInputs {
            root,
            tsconfig,
            tsconfig_catalog,
            graph_files,
        };
        let (source_buckets, _, unresolved) = graph_files
            .indexable()
            .par_iter()
            .fold(
                Default::default,
                |(mut buckets, mut intern, mut unresolved): (
                    SourceBuckets,
                    SymbolIndexInterner,
                    Vec<Arc<Path>>,
                ),
                 path| {
                    let Some((file, symbols)) = facts
                        .get_ts_facts(path)
                        .and_then(|file| file.symbols.as_ref().map(|symbols| (file, symbols)))
                    else {
                        return (buckets, intern, unresolved);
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

                    let resolve = |key: &str, kind, from: &Path| {
                        redirected_file_import(key, kind, from, workspace, resolver, graph_files)
                    };
                    let resolve_created = |key: &str, _kind, from: &Path| {
                        created_require_file_import(
                            key,
                            from,
                            created_require_workspace,
                            graph_files,
                        )
                    };
                    let mut record = |target: &Path| {
                        buckets
                            .entry(intern.path(target))
                            .or_default()
                            .push(SourceBucketEntry::File(importer.clone()));
                    };
                    for import in file.imports.iter().filter(|import| file_redirect(import)) {
                        if let Some(target) = resolve(&import.specifier, import.kind, path) {
                            record(target);
                        }
                    }
                    for (key, base) in &file.namespaces.created_require_redirects {
                        let require = |from: &Path| resolve_created(key, ImportKind::Require, from);
                        if let Some(from) = loader_path(base, path) {
                            if let Some(target) = require(&from) {
                                record(target);
                            }
                        } else {
                            // A dynamic base may select any workspace scope. Only
                            // include package redirects matching this literal key.
                            for package in created_require_workspace
                                .packages
                                .iter()
                                .chain(created_require_workspace.root_package.iter())
                            {
                                if let Some(target) = require(&package.dir) {
                                    record(target);
                                }
                            }
                        }
                    }

                    let classify = |source: &str, kind| {
                        resolver
                            .classify_import(source, path, workspace, graph_files, kind)
                            .preferred_path()
                            .and_then(|target| graph_files.visible_path(target))
                    };
                    for ni in &symbols.imports {
                        if let Some(target) = classify(&ni.source, ni.import_kind()) {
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
                            if let Some(target) = classify(source, exp.import_kind()) {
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
                    let mut readers = ModuleReaders {
                        buckets: &mut buckets,
                        intern: &mut intern,
                        file: &importer,
                        resolve: &|source, kind| {
                            let read = (source, kind);
                            let (target, kind) =
                                resolve_module_read(read, path, resolver, workspace, graph_files)?;
                            Some((graph_files.visible_path(&target)?, kind))
                        },
                    };
                    readers.insert_reads(file, symbols);
                    readers.insert_barrel(symbols);
                    insert_glob_readers(
                        &mut buckets,
                        &mut intern,
                        &glob_inputs,
                        &importer,
                        path,
                        file,
                        &mut unresolved,
                    );
                    (buckets, intern, unresolved)
                },
            )
            .reduce(
                Default::default,
                |(left, _, mut left_unresolved), (right, _, right_unresolved)| {
                    left_unresolved.extend(right_unresolved);
                    (
                        merge_source_buckets(left, right),
                        SymbolIndexInterner::default(),
                        left_unresolved,
                    )
                },
            );

        Self::from_source_buckets_and_globs(source_buckets, unresolved)
    }
}

