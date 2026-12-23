type Symbols = Option<Arc<crate::codebase::ts_symbols::FileSymbols>>;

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

    let visible_files: Vec<PathBuf> = visible_paths
        .iter()
        .map(|path| crate::codebase::ts_resolver::normalize_path(path))
        .collect();
    let dataset = session.dataset(&root);
    let workspace = dataset.workspace();
    let catalog = match tsconfig {
        None => crate::codebase::ts_resolver::TsConfigCatalog::from_visible_and_sources_with_workspace(
            &root,
            std::slice::from_ref(&root),
            visible_paths,
            &dataset.sources_for(&root),
            &workspace,
        ),
        Some(path) => {
            let forced = session.tsconfig(&root, Some(path))?;
            let path = crate::config::resolve(&root, path);
            crate::codebase::ts_resolver::TsConfigCatalog::forced(
                &root,
                (*forced).clone(),
                Some(crate::codebase::ts_resolver::normalize_path(&path)),
            )
        }
    };
    let graph_files = crate::codebase::dependencies::graph::GraphFiles::from_files(visible_files);
    let files = discover_react_files_from_visible(&root, file_config, scan_targets, visible_paths)?;
    let observer = crate::diagnostics::current();
    // Each scanned file is parsed once, for its usages and its export names.
    let parsed: dashmap::DashMap<PathBuf, Symbols> = dashmap::DashMap::new();
    let facts: Vec<(&PathBuf, UsageFileFacts)> = files
        .par_iter()
        .filter_map(|file| {
            crate::diagnostics::with_observer(observer.clone(), || {
                let (facts, symbols) = scan_file(file, sources)?;
                parsed.insert(file.clone(), Some(symbols));
                Some((file, facts))
            })
        })
        .collect();
    // A barrel outside the scanned files is read when an import reaches it.
    let symbols = |path: &Path| -> Symbols {
        // A hit takes a shared lock; only a miss takes the exclusive one.
        if let Some(symbols) = parsed.get(path) {
            return symbols.clone();
        }
        parsed
            .entry(path.to_path_buf())
            .or_insert_with(|| scan_file(path, sources).map(|(_, symbols)| symbols))
            .clone()
    };
    let linker = link::Linker {
        resolver: crate::codebase::ts_resolver::ScopedImportResolver::new_in_session(
            &catalog,
            &graph_files,
            session,
        ),
        workspace: &workspace,
        files: &graph_files,
        symbols: &symbols,
        target: &target_abs,
        symbol: symbol.as_deref(),
        answers: Default::default(),
    };
    let facts: Vec<_> = facts.iter().map(|(file, facts)| (*file, facts)).collect();
    let (callsites, importer_files) = report::matches(&root, &facts, &linker);

    let stories = include
        .stories
        .then(|| filter_importers(&importer_files, is_story));
    let tests = include
        .tests
        .then(|| filter_importers(&importer_files, is_test));
    let prop_types = include
        .prop_types
        .then(|| prop_type_names_with_sources(&candidate, sources));

    Ok(UsagesReport {
        target: UsagesTarget {
            file: relative_string(&root, &candidate),
            symbol,
        },
        callsites,
        stories,
        tests,
        prop_types,
    })
}

fn scan_file(
    file: &Path,
    sources: Option<&crate::codebase::ts_source::SourceStore>,
) -> Option<(
    UsageFileFacts,
    Arc<crate::codebase::ts_symbols::FileSymbols>,
)> {
    let source = crate::codebase::ts_source::SourceStore::read_optional(sources, file)?;
    ast::with_program(file, &source, |program, _src| {
        let symbols = crate::codebase::ts_symbols::extract_symbols_from_program(program, &source);
        (
            collect_usage_file_facts(file, &source, program),
            Arc::new(symbols),
        )
    })
    .ok()
}
