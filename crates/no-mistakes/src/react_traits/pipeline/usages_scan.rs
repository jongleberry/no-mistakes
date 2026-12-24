#[expect(clippy::too_many_arguments, reason = "the request's inputs, passed once")]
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

    let imports = ImportSources::from_visible(&root, visible_paths, session, tsconfig)?;
    let files = discover_react_files_from_visible(&root, file_config, scan_targets, visible_paths)?;
    let observer = crate::diagnostics::current();
    // Each scanned file is parsed once, for its usages and its export names.
    let parsed: dashmap::DashMap<PathBuf, link::Symbols> = dashmap::DashMap::new();
    let scanned: Vec<Result<(&PathBuf, UsageFileFacts)>> = files
        .par_iter()
        .map(|file| {
            crate::diagnostics::with_observer(observer.clone(), || {
                let (facts, symbols) = scan_file(file, sources)?;
                parsed.insert(file.clone(), Ok(Some(symbols)));
                Ok((file, facts))
            })
        })
        .collect();
    // A scanned file could render the target, so one that cannot be read or
    // parsed fails the report. The first in file order is named on every run.
    let facts = scanned.into_iter().collect::<Result<Vec<_>>>()?;
    // A barrel outside the scanned files is read when an import reaches it.
    let symbols = |path: &Path| -> link::Symbols {
        // A hit takes a shared lock; only a miss takes the exclusive one.
        if let Some(symbols) = parsed.get(path) {
            return symbols.clone();
        }
        parsed
            .entry(path.to_path_buf())
            .or_insert_with(|| {
                scan_file(path, sources)
                    .map(|(_, symbols)| Some(symbols))
                    .map_err(|error| error.to_string())
            })
            .clone()
    };
    let linker = link::Linker {
        lookup: imports.lookup(session),
        symbols: &symbols,
        target: &target_abs,
        symbol: symbol.as_deref(),
        answers: Default::default(),
    };
    let facts: Vec<_> = facts.iter().map(|(file, facts)| (*file, facts)).collect();
    let (callsites, importer_files) = report::matches(&root, &facts, &linker)?;

    let stories = include
        .stories
        .then(|| filter_importers(&importer_files, is_story));
    let tests = include
        .tests
        .then(|| filter_importers(&importer_files, is_test));
    let prop_types = include
        .prop_types
        .then(|| prop_type_names_with_sources(&candidate, sources));
    let (prop_types, prop_types_error) = helpers::prop_type_fields(prop_types);

    Ok(UsagesReport {
        target: UsagesTarget {
            file: relative_string(&root, &candidate),
            symbol,
        },
        callsites,
        stories,
        tests,
        prop_types,
        prop_types_error,
    })
}

fn scan_file(
    file: &Path,
    sources: Option<&crate::codebase::ts_source::SourceStore>,
) -> Result<(
    UsageFileFacts,
    Arc<crate::codebase::ts_symbols::FileSymbols>,
)> {
    let source = crate::codebase::ts_source::SourceStore::read_prepared_or_open(sources, file)
        .map_err(|error| anyhow::anyhow!("failed to read {}: {error}", file.display()))?;
    ast::with_program(file, &source, |program, _src| {
        let symbols = crate::codebase::ts_symbols::extract_symbols_from_program(program, &source);
        (
            collect_usage_file_facts(file, &source, program),
            Arc::new(symbols),
        )
    })
}
