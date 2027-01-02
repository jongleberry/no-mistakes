#[expect(
    clippy::too_many_arguments,
    reason = "the request's inputs, passed once"
)]
fn run_usages_from_visible(
    root: &Path,
    target: &str,
    scan_targets: &[String],
    include: &UsagesInclude,
    file_config: &crate::react_traits::report::types::FileConfig,
    visible_paths: &[PathBuf],
    sources: Option<&crate::codebase::ts_source::SourceStore>,
    session: &AnalysisSession,
    tsconfig: Option<&Path>,
) -> Result<UsagesReport> {
    let root = crate::codebase::ts_source::normalize_discovery_path(root);
    let (path_part, symbol) = split_target(target);
    let candidate = super::resolve_existing_target(&root, path_part)?;
    // `exists()` above guarantees this resolves; `?` keeps the rare race as an error.
    let target_abs = candidate.canonicalize()?;
    let target_path = helpers::target_file(&candidate, &target_abs);

    let imports = ImportSources::from_visible(&root, visible_paths, session, tsconfig)?;
    let files = discover_react_files_from_visible(&root, file_config, scan_targets, visible_paths)?;
    let observer = crate::diagnostics::current();
    // One read gives a file's usages and its export names.
    let reads = read::Reads::default();
    let lookup = imports.lookup(session);
    // Read the export chain first so the scan reuses those parses, even for
    // declarations outside the scan. Other files need only usage facts.
    let selection = include.prop_types.then(|| {
        let details = |path: &Path| {
            let read = reads
                .entry(path.to_owned())
                .or_insert_with(|| read::read_with_target(path, sources, session, Some(&root)));
            read::symbols(&read)
        };
        if symbol.is_none() {
            details(&target_path);
        }
        selection::resolve(&target_path, symbol.as_deref(), &lookup, &details)
    });
    let facts: Vec<(&PathBuf, Arc<UsageFileFacts>)> = files
        .par_iter()
        .filter_map(|file| {
            crate::diagnostics::with_observer(observer.clone(), || {
                if let Some(read) = reads.get(file) {
                    return Some((file, Arc::clone(&read.as_ref().ok()?.0)));
                }
                let read = read::read_file(file, sources, session);
                reads.insert(file.clone(), read.clone());
                Some((file, read.ok()?.0))
            })
        })
        .collect();
    // A barrel outside the scanned files is read when an import reaches it.
    let symbols = |path: &Path| -> link::Symbols {
        // A hit takes a shared lock; only a miss takes the exclusive one.
        if let Some(read) = reads.get(path) {
            return read::symbols(&read);
        }
        let read = reads
            .entry(path.to_path_buf())
            .or_insert_with(|| read::read_file(path, sources, session));
        read::symbols(&read)
    };
    let linker = link::Linker {
        lookup,
        symbols: &symbols,
        target: &target_abs,
        symbol: symbol.as_deref(),
        answers: Default::default(),
    };
    let facts: Vec<_> = facts
        .iter()
        .map(|(file, facts)| (*file, &**facts))
        .collect();
    let (callsites, importer_files) = report::matches(&root, &facts, &linker);

    let stories = include
        .stories
        .then(|| filter_importers(&importer_files, is_story));
    let tests = include
        .tests
        .then(|| filter_importers(&importer_files, is_test));
    let prop_types = include.prop_types.then(|| {
        symbols(&target_path)
            .map(|facts| helpers::prop_type_names_from_symbols(&facts))
            .or_else(|| prop_type_names_with_sources(&target_path, sources))
            .unwrap_or_default()
    });

    let components = selection
        .as_ref()
        .and_then(|selected| reads.get(&selected.file))
        .and_then(|r| r.value().as_ref().ok().map(|v| Arc::clone(&v.2)))
        .unwrap_or_default();
    let mut incomplete_files = read::report_gaps(&root, &reads, &linker);
    Ok(UsagesReport {
        target: read::target(
            relative_string(&root, &candidate),
            symbol,
            selection.as_ref(),
            &components,
            &mut incomplete_files,
        ),
        callsites,
        stories,
        tests,
        prop_types,
        incomplete_files,
    })
}
