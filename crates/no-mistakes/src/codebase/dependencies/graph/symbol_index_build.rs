include!("symbol_index_glob_readers.rs");
include!("symbol_index_redirects.rs");

impl SymbolIndex {
    fn build_index(
        glob_inputs: &GlobMatchInputs<'_>,
        resolver: &dyn ImportResolution,
        facts: &dyn TsFactLookup,
        workspace: &crate::codebase::workspace_resolution::IndexedWorkspaceMap,
        created_require_workspace: &crate::codebase::workspace_resolution::IndexedWorkspaceMap,
    ) -> Self {
        let graph_files = glob_inputs.graph_files;
        let (source_buckets, _, mut gaps) = graph_files
            .indexable()
            .par_iter()
            .fold(
                || (SourceBuckets::default(), SymbolIndexInterner::default(), Vec::new()),
                |(mut buckets, mut intern, mut gaps), path| {
                    let Some((file, symbols)) = facts
                        .get_ts_facts(path)
                        .and_then(|file| file.symbols.as_ref().map(|symbols| (file, symbols)))
                    else {
                        return (buckets, intern, gaps);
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

                    let classify = |source: &str, kind| {
                        let found = resolver.classify_import(source, path, workspace, graph_files, kind);
                        [found.typescript_preferred_path(), found.additional_runtime_path(kind)]
                            .map(|target| target.and_then(|file| graph_files.visible_path(file)))
                            .into_iter()
                            .flatten()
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
                    let start = file.imports.len().saturating_sub(file.jsdoc_import_count);
                    for (i, import) in file.imports.iter().enumerate() {
                        let mut resolved = false;
                        if file_import(import) {
                            for target in classify(&import.specifier, import.kind) {
                                resolved = true;
                                record(target);
                            }
                        }
                        if i < start || resolved {
                            continue;
                        }
                        let specifier = &import.specifier;
                        let detail = if import.computed {
                            "Unsupported JSDoc type import"
                        } else if specifier_is_local(specifier)
                            || resolver.matches_paths_alias(specifier, path)
                            || workspace.recognizes_specifier_from(specifier, path)
                        {
                            "Unresolved JSDoc type import"
                        } else {
                            continue;
                        };
                        let message = format!("{detail} on line {}: {specifier}", import.line);
                        gaps.push((path.clone(), message));
                    }
                    for (key, base) in &file.namespaces.created_require_redirects {
                        let require = |from: &Path| resolve_created(key, ImportKind::Require, from);
                        if let Some(from) = crate::codebase::dependencies::extract::loader_path(base, path) {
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

                    for ni in &symbols.imports {
                        for target in classify(&ni.source, ni.import_kind()) {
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
                            for target in classify(source, exp.import_kind()) {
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
                            resolve_module_reads((source, kind), path, resolver, workspace, graph_files)
                                .map(|entry| {
                                    let (target, edge) = entry?;
                                    Some((graph_files.visible_path(&target)?, edge))
                                })
                        },
                    };
                    readers.insert_reads(file, symbols);
                    readers.insert_barrel(symbols);
                    insert_glob_readers(&mut buckets, &mut intern, glob_inputs, &importer, file);
                    (buckets, intern, gaps)
                },
            )
            .reduce(
                || (SourceBuckets::default(), SymbolIndexInterner::default(), Vec::new()),
                |(left, _, mut gaps), (right, _, other)| {
                    gaps.extend(other);
                    (
                        merge_source_buckets(left, right),
                        SymbolIndexInterner::default(),
                        gaps,
                    )
                },
            );

        let mut index = Self::from_source_buckets(source_buckets);
        gaps.sort();
        gaps.dedup_by(|a, b| a.0 == b.0);
        index.jsdoc_gaps = gaps;
        index
    }
}
