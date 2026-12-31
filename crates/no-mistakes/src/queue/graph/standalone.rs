use super::{
    build_filter, build_prepared_report, build_report, queue_project_facts_from_ts,
    resolve_queue_relationships_with_resolver, ConfiguredTestScope, FileFacts, InternalProducer,
    InternalWorker, Path, PathBuf, PreparedProjectReport, ProjectReport,
};
use std::collections::HashMap;

pub(super) fn analyze_project(
    root: &Path,
    tsconfig_path: Option<&Path>,
    config_path: Option<&Path>,
    filters: &[String],
    snapshot: crate::codebase::ts_source::VisiblePathSnapshot,
) -> anyhow::Result<ProjectReport> {
    analyze_project_inner(
        root,
        tsconfig_path,
        config_path,
        filters,
        snapshot,
        build_report,
    )
    .map(|(mut report, _, diagnostics)| {
        super::warnings::append(&mut report, diagnostics);
        report
    })
}

#[doc(hidden)]
pub fn analyze_project_indexed_with_config(
    root: &Path,
    tsconfig_path: Option<&Path>,
    config_path: Option<&Path>,
    filters: &[String],
) -> anyhow::Result<PreparedProjectReport> {
    let root = root.canonicalize().unwrap_or_else(|_| root.to_path_buf());
    let snapshot = crate::codebase::ts_source::VisiblePathSnapshot::new(&root);
    analyze_project_inner(
        &root,
        tsconfig_path,
        config_path,
        filters,
        snapshot,
        build_prepared_report,
    )
    .map(|(mut report, config, diagnostics)| {
        super::warnings::append(&mut report.report, diagnostics);
        report.with_topic_clusters(&config)
    })
}

fn analyze_project_inner<T>(
    root: &Path,
    tsconfig_path: Option<&Path>,
    config_path: Option<&Path>,
    filters: &[String],
    snapshot: crate::codebase::ts_source::VisiblePathSnapshot,
    builder: impl FnOnce(
        &Path,
        Vec<InternalProducer>,
        Vec<InternalWorker>,
        &HashMap<PathBuf, FileFacts>,
        &ConfiguredTestScope,
    ) -> T,
) -> anyhow::Result<(
    T,
    std::sync::Arc<super::NoMistakesConfig>,
    Vec<crate::queue::Diagnostic>,
)> {
    let session =
        crate::codebase::analysis_session::AnalysisSession::new(crate::diagnostics::current());
    session.insert_visible_paths(root, std::sync::Arc::new(snapshot));
    let dataset = session.dataset(root);
    let visible_paths = dataset.paths_for(root);
    let sources = dataset.sources_for(root);
    let visible_files =
        crate::codebase::ts_source::discover_files_from_visible(root, &[], &visible_paths);
    let visible_set: crate::fx::PathSet = visible_files.iter().cloned().collect();
    // Keep an explicit config as an intentional override, but select aliases
    // from each workspace package for automatic standalone queue analysis.
    // `visible_paths` is frozen by the snapshot above, so catalog construction
    // does not rediscover or reread the automatic root config.
    let tsconfig_catalog = match tsconfig_path {
        Some(path) => {
            let tsconfig = crate::codebase::ts_resolver::resolve_tsconfig_from_visible_and_sources(
                Some(path),
                root,
                &visible_paths,
                &sources,
            );
            let tsconfig = tsconfig?;
            crate::codebase::ts_resolver::TsConfigCatalog::forced(root, tsconfig, None)
        }
        None => crate::codebase::ts_resolver::TsConfigCatalog::from_visible_and_sources(
            root,
            &[],
            &visible_paths,
            &sources,
        ),
    };
    let filter = build_filter(filters)?;
    let config = dataset.config(config_path)?;
    let roles = config.queue_factory_roles();
    let files = visible_files
        .into_iter()
        .filter(|path| {
            path.extension()
                .and_then(|extension| extension.to_str())
                .is_some_and(|extension| {
                    crate::codebase::ts_source::TS_JS_EXTENSIONS.contains(&extension)
                })
        })
        .filter(|path| {
            filter
                .as_ref()
                .is_none_or(|f| f.is_match(path.strip_prefix(root).unwrap_or(path)))
        })
        .collect::<Vec<_>>();
    let mut context = crate::codebase::ts_source::facts::TsFactContext::new(root);
    context.queue_project_factory_names = roles.queue_names();
    context.queue_factory_roles = roles;
    context.kafka_ts_glob = crate::codebase::lang_frontends::kafka_ts_glob_from_v2(&config);
    let ts_facts =
        crate::codebase::ts_source::facts::collect_ts_facts_with_context_sources_and_session(
            &session,
            &files,
            crate::codebase::ts_source::facts::TsFactPlan {
                queue_project: true,
                kafka_ts: context.kafka_ts_glob.is_some(),
                ..Default::default()
            },
            &context,
            &sources,
        );
    crate::invocation::check_timeout()?;
    let diagnostics = ts_facts
        .iter()
        .filter_map(|(path, file)| {
            if let Some(error) = &file.operational_error {
                if crate::codebase::ts_source::SourceStore::listed_reason(error) {
                    return None;
                }
                let mut diagnostic = super::warnings::warning(root, path, error);
                diagnostic.message = format!("queue analysis skipped this file: {error}");
                return Some(diagnostic);
            }
            let error = file.parse_error.as_deref()?;
            Some(super::warnings::warning(root, path, error))
        })
        .collect();
    let lang = crate::queue::lang::language_queue_sites(
        root,
        &session,
        &config,
        filter.as_ref(),
        Some(&ts_facts),
    )?;
    let mut facts = queue_project_facts_from_ts(ts_facts, filter.as_ref(), root);
    crate::queue::globs::record_unmatched_globs(root, &config, &session, &mut facts);
    crate::queue::job_options::stamp(&mut facts, &config.queues);

    let scoped_resolver = crate::codebase::ts_resolver::ScopedImportResolver::new_in_session(
        &tsconfig_catalog,
        &visible_set,
        &session,
    )
    .with_queue_compatibility(root);
    let workspace = dataset.workspace();
    let resolver = crate::codebase::ts_resolver::WorkspaceFallbackResolver::new(
        &scoped_resolver,
        &workspace,
        &visible_set,
    );
    let mut test_scope = ConfiguredTestScope::from_session(root, &config, &visible_paths, &session);
    test_scope.gaps = lang.gaps;
    let report = resolve_queue_relationships_with_resolver(
        root,
        &mut facts,
        &resolver,
        &test_scope,
        |root, mut producers, mut workers, facts| {
            producers.extend(lang.producers);
            workers.extend(lang.workers);
            builder(root, producers, workers, facts, &test_scope)
        },
    );
    Ok((report, config, diagnostics))
}
