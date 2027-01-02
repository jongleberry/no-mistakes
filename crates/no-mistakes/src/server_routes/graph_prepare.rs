#[doc(hidden)]
pub fn prepare_analysis(
    root: &Path,
    tsconfig_path: Option<&Path>,
) -> anyhow::Result<PreparedServerAnalysis> {
    prepare_analysis_with_config(root, tsconfig_path, None)
}

/// Prepare server routes with the supplied configuration path or automatic discovery.
#[doc(hidden)]
pub fn prepare_analysis_with_config(
    root: &Path,
    tsconfig_path: Option<&Path>,
    config_path: Option<&Path>,
) -> anyhow::Result<PreparedServerAnalysis> {
    let root = root.canonicalize().unwrap_or(root.to_path_buf());
    let session =
        crate::codebase::analysis_session::AnalysisSession::new(crate::diagnostics::current());
    let snapshot = std::sync::Arc::new(
        crate::codebase::ts_source::VisiblePathSnapshot::new_observed(
            &root,
            session.observer().cloned(),
        ),
    );
    session.insert_visible_paths(&root, snapshot.clone());
    let visible_paths = snapshot.paths_for(&root);
    let sources = snapshot.source_store_for(&root);
    let tsconfig = resolve_tsconfig(&root, tsconfig_path, &visible_paths, &sources)?;
    let config = Some(crate::config::v2::load_v2_config_from_source_store(
        &root,
        config_path,
        &visible_paths,
        &sources,
    )?);
    let extra_skip = config
        .as_ref()
        .map(|config| config.filesystem.skip_directories.as_slice())
        .unwrap_or(&[]);
    let source_files = discover_source_files_from_visible(&root, extra_skip, &visible_paths);
    let mut fact_context = crate::codebase::ts_source::facts::TsFactContext::new(&root);
    if let Some(config) = &config {
        // Project discovery can run MSBuild. Share the filter with every route collector.
        configure_route_filter(&mut fact_context, config, || {
            (*session.test_file_filter_with_visible(&root, config, Some(&visible_paths))).clone()
        });
    }
    let facts =
        crate::codebase::ts_source::facts::collect_ts_facts_with_context_sources_and_session(
            &session,
            &source_files,
            crate::codebase::ts_source::facts::TsFactPlan {
                route_refs: true,
                project_http_calls: !fact_context.http_client_helpers.is_empty(),
                module_bindings: !fact_context.http_client_helpers.is_empty(),
                server_routes: true,
                next_mappings: true,
                imports: needs_sibling_imports(&source_files, &sources),
                ..Default::default()
            },
            &fact_context,
            &sources,
        );
    crate::invocation::check_timeout()?;
    for warning in sources.automatic_skip_warnings(&root) {
        crate::diagnostics::print_stderr(format_args!(
            "warning: routes may be incomplete: {warning}"
        ));
    }
    let client_relationships = PreparedClientRelationships::new(&source_files, &tsconfig, &session);
    Ok(PreparedServerAnalysis {
        root,
        source_files: std::sync::Arc::new(source_files),
        tsconfig,
        config,
        facts,
        client_relationships,
        session,
    })
}

#[doc(hidden)]
pub fn prepare_analysis_with_shared_facts(
    root: &Path,
    tsconfig: &TsConfig,
    config: &crate::config::v2::NoMistakesConfig,
    source_files: &[PathBuf],
    shared: &crate::codebase::check_facts::CheckFactMap,
) -> PreparedServerAnalysis {
    prepare_analysis_with_shared_facts_and_session(
        root,
        tsconfig,
        config,
        source_files,
        shared,
        crate::codebase::analysis_session::AnalysisSession::disabled(),
    )
}

#[doc(hidden)]
pub fn prepare_analysis_with_shared_facts_and_session(
    root: &Path,
    tsconfig: &TsConfig,
    config: &crate::config::v2::NoMistakesConfig,
    source_files: &[PathBuf],
    shared: &crate::codebase::check_facts::CheckFactMap,
    session: std::sync::Arc<crate::codebase::analysis_session::AnalysisSession>,
) -> PreparedServerAnalysis {
    // Shared facts cover the whole graph; `filesystem.skipDirectories` narrows
    // only the server files, as in `prepare_analysis`.
    let source_files =
        discover_source_files_from_visible(root, &config.filesystem.skip_directories, source_files);
    let facts = crate::codebase::ts_source::facts::TsFactMap::from_shared_iter_with_plan(
        source_files.iter().filter_map(|path| {
            shared
                .ts
                .get(path)
                .map(|facts| (path.clone(), facts.ts.clone()))
        }),
        shared.graph_plan(),
    );
    let client_relationships = PreparedClientRelationships::new(&source_files, tsconfig, &session);
    PreparedServerAnalysis {
        root: root.to_path_buf(),
        source_files: std::sync::Arc::new(source_files),
        tsconfig: tsconfig.clone(),
        config: Some(config.clone()),
        facts,
        client_relationships,
        session,
    }
}

fn resolve_tsconfig(
    root: &Path,
    explicit: Option<&Path>,
    visible_paths: &[PathBuf],
    sources: &crate::codebase::ts_source::SourceStore,
) -> anyhow::Result<TsConfig> {
    let explicit_path = explicit.is_some();
    let path = match explicit {
        Some(path) => Some(crate::config::resolve(root, path)),
        None => find_tsconfig_from_visible(root, visible_paths),
    };
    match path {
        Some(path) if explicit_path => {
            crate::codebase::ts_resolver::load_tsconfig_from_source_store(&path, sources)
                .context(format!("loading tsconfig {}", path.display()))
        }
        Some(path) => Ok(
            crate::codebase::ts_resolver::load_tsconfig_from_source_store(&path, sources)
                .unwrap_or_else(|_| empty_tsconfig(root)),
        ),
        None => Ok(empty_tsconfig(root)),
    }
}

fn empty_tsconfig(root: &Path) -> TsConfig {
    TsConfig {
        dir: root.to_path_buf(),
        paths_dir: root.to_path_buf(),
        paths: Vec::new(),
        base_url: None,
    }
}

pub(super) fn build_filter(filters: &[String]) -> anyhow::Result<Option<GlobSet>> {
    if filters.is_empty() {
        return Ok(None);
    }
    let mut builder = GlobSetBuilder::new();
    for filter in filters {
        builder.add(GlobBuilder::new(filter).literal_separator(false).build()?);
    }
    Ok(Some(builder.build()?))
}

// Only autoload's index-sibling check needs general runtime imports. A loader
// can arrive through a barrel, and any file can load a sibling, so decide for
// the entire inventory before the single AST pass. SourceStore shares the reads.
fn needs_sibling_imports(
    files: &[PathBuf],
    sources: &crate::codebase::ts_source::SourceStore,
) -> bool {
    use no_mistakes_rule_kernel::source_access::reread_source;
    use rayon::prelude::*;
    // Conservative presence check only. Keep the full plan for an escaped
    // '@' (hex, Unicode or octal), or a possible prefix up to the first
    // escape. A doubled backslash would put a literal backslash in the name.
    static CANDIDATE: std::sync::LazyLock<regex::Regex> = std::sync::LazyLock::new(|| {
        regex::Regex::new(r"@fastify/autoload|@(?:f[a-z/]*)?\\[^\\]|\\(?:x40|u0040|u\{0*40\}|100)")
            .unwrap()
    });
    files.par_iter().any(|path| {
        // Fact collection reports any cached read failure for this path.
        crate::invocation::check_timeout().is_err()
            || reread_source(sources, path).is_some_and(|source| CANDIDATE.is_match(&source))
    })
}
