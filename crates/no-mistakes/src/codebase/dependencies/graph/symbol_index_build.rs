impl SymbolIndex {
    fn build_index(
        resolver: &dyn ImportResolution,
        graph_files: &GraphFiles,
        facts: &dyn TsFactLookup,
        workspace: &crate::codebase::workspace_resolution::IndexedWorkspaceMap,
        created_require_workspace: &crate::codebase::workspace_resolution::IndexedWorkspaceMap,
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
                            let found =
                                resolver.classify_import(source, path, workspace, graph_files, kind);
                            let package = !source.starts_with('.') && found.workspace_path().is_some();
                            let target = graph_files.visible_path(found.preferred_path()?)?;
                            Some((target, reader_edge_kind(kind, package)))
                        },
                    };
                    readers.insert_reads(file, symbols);
                    readers.insert_barrel(symbols);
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
fn file_redirect(import: &ExtractedImport) -> bool {
    let file_only = matches!(import.kind, ImportKind::Require | ImportKind::Dynamic)
        || (import.kind == ImportKind::Static && import.side_effect_only);
    file_only && !import.computed && import.specifier.starts_with('#')
}

fn redirected_file_import<'a>(
    key: &str,
    kind: ImportKind,
    path: &Path,
    workspace: &crate::codebase::workspace_resolution::IndexedWorkspaceMap,
    resolver: &dyn ImportResolution,
    graph_files: &'a GraphFiles,
) -> Option<&'a Path> {
    let package = workspace.nearest_package(path)?;
    if !package.redirects_to_package(key, kind.into(), resolver.custom_conditions(path)) {
        return None;
    }
    let import_result = resolver.classify_import(key, path, workspace, graph_files, kind);
    graph_files.visible_path(import_result.preferred_path()?)
}

fn created_require_file_import<'a>(
    key: &str,
    path: &Path,
    workspace: &crate::codebase::workspace_resolution::IndexedWorkspaceMap,
    graph_files: &'a GraphFiles,
) -> Option<&'a Path> {
    let resolved =
        workspace.resolve_created_require_redirect_from_file_visible(key, path, graph_files)?;
    graph_files.visible_path(&resolved)
}

fn loader_path(
    base: &crate::codebase::dependencies::extract::RequireBase,
    path: &Path,
) -> Option<PathBuf> {
    use crate::codebase::dependencies::extract::RequireBase;
    use url::Url;
    match base {
        RequireBase::Module => Some(path.to_owned()),
        RequireBase::RelativeUrl(value) => Url::from_file_path(path)
            .ok()?
            .join(value)
            .ok()?
            .to_file_path()
            .ok(),
        RequireBase::Literal(value) if Path::new(value).is_absolute() => Some(PathBuf::from(value)),
        RequireBase::Literal(value) => Url::parse(value).ok()?.to_file_path().ok(),
        RequireBase::Unknown => None,
    }
}
