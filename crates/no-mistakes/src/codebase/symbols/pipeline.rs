pub fn collect_entries(args: &SymbolsArgs) -> Result<SymbolBatch> {
    collect_entries_with_timings(args, None)
}

pub fn collect_entries_with_prepared_facts(
    args: &SymbolsArgs,
    root: &Path,
    catalog: &crate::codebase::ts_resolver::TsConfigCatalog,
    visible_files: &dyn crate::codebase::ts_resolver::VisiblePathLookup,
    facts: &crate::codebase::check_facts::CheckFactMap,
    supplemental: &crate::codebase::check_facts::CheckFactMap,
    session: &crate::codebase::analysis_session::AnalysisSession,
) -> Result<SymbolBatch> {
    let cwd = std::env::current_dir().context("reading current directory")?;
    let abs_files = resolve_input_files(&args.files, root, &cwd);
    let kind_filter = build_kind_filter(&args.kinds);
    let resolver = crate::codebase::ts_resolver::ScopedImportResolver::from_lookup(
        catalog,
        visible_files,
        Some(session),
    );
    // Keep resolver targets in the same lexical namespace as the frozen facts.
    // In particular, a tsconfig alias below a symlinked root can resolve to its
    // real target even though the report's files are keyed by the symlink path.
    let remapper = crate::codebase::ts_source::FrozenPathRemapper::from_paths(
        visible_files.visible_cache_key(),
    );
    let entries = abs_files
        .iter()
        .map(|path| {
            ensure_supported_symbol_input(root, path)?;
            let file = facts
                .ts
                .get(path)
                .filter(|facts| facts.symbols.is_some())
                .or(supplemental
                    .ts
                    .get(path)
                    .filter(|facts| facts.symbols.is_some()))
                .or(facts.ts.get(path))
                .or(supplemental.ts.get(path))
                .with_context(|| format!("reading {}", path.display()))?;
            let symbols = if file.legacy_symbol_parse_error.is_none() {
                file.legacy_symbols.clone().or(file.symbols.clone())
            } else {
                None
            }
            .with_context(|| {
                match file
                    .legacy_symbol_parse_error
                    .as_ref()
                    .or(file.parse_error.as_ref())
                {
                    Some(error) => no_mistakes_ts_facts::syntax_error::located(
                        crate::codebase::ts_source::relative_slash_path(root, path),
                        error,
                    ),
                    None => "shared analyzeProject facts are missing symbols".to_string(),
                }
            })?;
            build_entry_from_symbols(
                path,
                root,
                &resolver,
                &remapper,
                symbols.as_ref().clone(),
                args.include,
                kind_filter.as_ref(),
            )
        })
        .collect();
    SymbolBatch::finish(args, entries)
}

fn collect_entries_with_timings(
    args: &SymbolsArgs,
    mut timings: Option<&mut crate::codebase::timing::PhaseTimings>,
) -> Result<SymbolBatch> {
    let cwd = std::env::current_dir().context("reading current directory")?;
    let root = resolve_root(args.root.as_deref(), &cwd);
    let session =
        crate::codebase::analysis_session::AnalysisSession::new(crate::diagnostics::current());
    let visible_snapshot = session.visible_paths(&root);
    session.prepare_source_config(&root, args.config.as_deref())?;
    let visible_paths = visible_snapshot.paths_for(&root);
    let tsconfig = match session.tsconfig(&root, args.tsconfig.as_deref()) {
        Ok(tsconfig) => tsconfig,
        Err(error) if args.tsconfig.is_some() => return Err(error),
        Err(_) => std::sync::Arc::new(TsConfig {
            dir: root.clone(),
            paths: Vec::new(),
            paths_dir: root.clone(),
            base_url: None,
        }),
    };
    let visible_files = visible_paths
        .iter()
        .map(|path| crate::codebase::ts_resolver::normalize_path(path))
        .collect::<std::collections::HashSet<_>>();
    let abs_files = resolve_input_files(&args.files, &root, &cwd);
    if let Some(timings) = &mut timings {
        timings.mark("search");
    }

    let kind_filter = build_kind_filter(&args.kinds);
    if let Some(timings) = &mut timings {
        timings.mark("ingest");
    }

    let symbol_paths = crate::codebase::ts_source::deduplicate_analysis_paths(abs_files.iter());
    let symbols = symbol_paths
        .par_iter()
        .map(|path| {
            let normalized = crate::codebase::ts_resolver::normalize_path(path);
            let result = ensure_supported_symbol_input(&root, &normalized)
                .and_then(|()| {
                    session
                        .read_named_source(&root, &normalized)
                        .with_context(|| format!("reading {}", normalized.display()))
                })
                .and_then(|source| {
                    session
                        .with_legacy_symbols_program(&normalized, &source, |program, source, _| {
                            crate::codebase::ts_symbols::extract_symbols_from_program(
                                program, source,
                            )
                        })
                        .map_err(|error| syntax_error_from_root(&root, error))
                });
            (normalized, result)
        })
        .collect::<std::collections::HashMap<_, _>>();
    let catalog = match args.tsconfig.as_deref() {
        None => crate::codebase::ts_resolver::TsConfigCatalog::from_visible(
            &root,
            std::slice::from_ref(&root),
            &visible_paths,
        ),
        Some(path) => {
            let path = crate::config::resolve(&root, path);
            crate::codebase::ts_resolver::TsConfigCatalog::forced(
                &root,
                (*tsconfig).clone(),
                Some(crate::codebase::ts_resolver::normalize_path(&path)),
            )
        }
    };
    let resolver = crate::codebase::ts_resolver::ScopedImportResolver::new_in_session(
        &catalog,
        &visible_files,
        &session,
    );
    let remapper =
        crate::codebase::ts_source::FrozenPathRemapper::from_paths(visible_paths.iter().cloned());
    let entries: Vec<Result<FileEntry>> = abs_files
        .par_iter()
        .map(|abs| {
            let symbols = symbols
                .get(&crate::codebase::ts_resolver::normalize_path(abs))
                .with_context(|| format!("reading {}", abs.display()))?
                .as_ref()
                .map_err(|error| anyhow::anyhow!("{error:#}"))?;
            build_entry_from_symbols(
                abs,
                &root,
                &resolver,
                &remapper,
                symbols.clone(),
                args.include,
                kind_filter.as_ref(),
            )
        })
        .collect();
    if let Some(timings) = &mut timings {
        timings.mark("parse+analysis");
    }

    SymbolBatch::finish(args, entries)
}

// The dependency graph can follow component imports, but the symbol parser
// expects a standalone module and would diagnose component markup as broken TS.
fn unsupported_symbol_reason(path: &Path) -> Option<&'static str> {
    let ext = path.extension()?;
    if ext.eq_ignore_ascii_case("svelte") {
        return Some(
            "symbols does not support Svelte components (.svelte). Use dependents to find importers.",
        );
    }
    ext.eq_ignore_ascii_case("vue")
        .then_some("symbols does not support Vue single-file components (.vue). Use dependents to find importers.")
}

fn ensure_supported_symbol_input(root: &Path, path: &Path) -> Result<()> {
    if let Some(reason) = unsupported_symbol_reason(path) {
        let file = crate::codebase::ts_source::relative_slash_path(root, path);
        anyhow::bail!("{file}: {reason}");
    }
    Ok(())
}
