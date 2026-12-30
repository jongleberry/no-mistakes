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
            .import_sources(Some(facts))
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
                        let sibling = (glob_inputs.report_roles && file.has_compiler_reference(path, source, kind))
                            .then(|| found.local_compiler_sibling(source, kind, graph_files)).flatten();
                        [found.typescript_preferred_path(), found.additional_runtime_path(kind).or(sibling.as_deref())]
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
                    for import in &file.imports {
                        if file_import(import) {
                            for target in classify(&import.specifier, import.kind) {
                                record(target);
                            }
                        }
                    }
                    for import in &file.jsdoc.imports {
                        let spec = &import.specifier;
                        let found = resolver.classify_import(spec, path, workspace, graph_files, import.kind);
                        let mut matched = false;
                        for target in classify(spec, import.kind) {
                            matched = true;
                            record(target);
                        }
                        if matched || found.workspace_path().and_then(|f| graph_files.visible_path(f)).is_some() {
                            continue;
                        }
                        if specifier_is_project(resolver, path, spec, &found, workspace) {
                            gaps.push(JsdocGap {
                                file: path.clone(),
                                specifier: Some(spec.clone()),
                                message: format!("Unresolved JSDoc type import on line {}: {spec}", import.line),
                            });
                        }
                    }
                    for gap in &file.jsdoc.gaps {
                        gaps.push(JsdocGap {
                            file: path.clone(),
                            specifier: None,
                            message: format!("Unsupported JSDoc type import on line {}: {}", gap.line, gap.text),
                        });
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

                    // ModuleReaders records the selected type members, or the
                    // whole namespace when selection is unknown. A second
                    // wildcard entry would mask that selection.
                    for ni in symbols.imports.iter().filter(|ni| !(ni.is_type_only && ni.imported == "*")) {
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
                    for ni in file.jsdoc.symbol_imports.iter().filter(|ni| ni.imported != "*") {
                        let found = resolver.classify_import(
                            &ni.source, path, workspace, graph_files, ImportKind::Type,
                        );
                        let target = found
                            .typescript_preferred_path()
                            .or_else(|| found.workspace_path())
                            .and_then(|file| graph_files.visible_path(file));
                        if let Some(target) = target {
                            insert_source_bucket_entry(
                                &mut buckets,
                                intern.path(target),
                                intern.string(&ni.imported),
                                (importer.clone(), intern.string(&ni.imported), false),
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
                            resolve_module_reads_with_roles((source, kind), path, resolver, workspace, graph_files,
                                glob_inputs.report_roles && file.has_compiler_reference(path, source, kind))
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
        gaps.dedup();
        index.jsdoc_gaps = gaps;
        index
    }
}
