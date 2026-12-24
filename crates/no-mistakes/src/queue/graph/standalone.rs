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
) -> anyhow::Result<T> {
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
    let loaded_config = if config_path.is_some() {
        Some(dataset.config(config_path)?)
    } else {
        dataset.config(None).ok()
    };
    let roles = loaded_config
        .as_ref()
        .map(|config| config.queue_factory_roles())
        .unwrap_or_default();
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
    let ts_facts =
        crate::codebase::ts_source::facts::collect_ts_facts_with_context_sources_and_session(
            &session,
            &files,
            crate::codebase::ts_source::facts::TsFactPlan {
                queue_project: true,
                ..Default::default()
            },
            &context,
            &sources,
        );
    crate::invocation::check_timeout()?;
    let mut facts = queue_project_facts_from_ts(ts_facts, filter.as_ref(), root);
    if let Some(config) = loaded_config.as_ref() {
        crate::queue::globs::record_unmatched_globs(root, config.as_ref(), &session, &mut facts);
        crate::queue::job_options::stamp(&mut facts, &config.queues);
    }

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
    let (lang_producers, lang_workers) = if let Some(config) = loaded_config.as_ref() {
        crate::queue::lang::language_queue_sites(root, &session, config.as_ref(), filter.as_ref())?
    } else {
        (Vec::new(), Vec::new())
    };
    let test_scope = loaded_config
        .as_ref()
        .map(|config| {
            ConfiguredTestScope::from_session(root, config.as_ref(), &visible_paths, &session)
        })
        .unwrap_or_else(ConfiguredTestScope::empty);
    Ok(resolve_queue_relationships_with_resolver(
        root,
        &facts,
        &resolver,
        &test_scope,
        |root, mut producers, mut workers, facts| {
            producers.extend(lang_producers);
            workers.extend(lang_workers);
            builder(root, producers, workers, facts, &test_scope)
        },
    ))
}
