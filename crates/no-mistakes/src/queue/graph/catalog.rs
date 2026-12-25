use super::{
    build_filter, build_report, queue_project_facts_from_shared,
    resolve_queue_relationships_with_resolver, ConfiguredTestScope, ProjectReport,
};
use crate::config::v2::NoMistakesConfig;
use std::path::Path;

/// What one caller of [`analyze_with`] selects and reports.
pub(super) struct Selection<'a> {
    pub(super) filters: &'a [String],
    /// Off for aggregate `check`: `empty-glob` belongs to `queues check`.
    pub(super) report_empty_globs: bool,
}

pub fn analyze_project_with_prepared_facts_and_catalog_and_session_for_check(
    root: &Path,
    tsconfig_catalog: &crate::codebase::ts_resolver::TsConfigCatalog,
    config: &NoMistakesConfig,
    shared: &crate::codebase::check_facts::CheckFactMap,
    session: &crate::codebase::analysis_session::AnalysisSession,
    sources: &crate::codebase::ts_source::SourceStore,
) -> anyhow::Result<(
    ProjectReport,
    crate::codebase::rules::allow_audit::QueueAuditResult,
)> {
    let (mut report, mut findings) = analyze_with(
        root,
        tsconfig_catalog,
        config,
        Selection {
            filters: &[],
            report_empty_globs: false,
        },
        shared,
        session,
        |root, producers, workers, facts, scope| {
            let report = build_report(root, producers, workers, facts, scope);
            let findings = scope
                .audit
                .as_ref()
                .filter(|_| shared.queue_paths.is_some())
                .map_or_else(Default::default, |audit| {
                    crate::codebase::rules::allow_audit::queues::finish(
                        root,
                        config,
                        sources,
                        audit,
                        shared.files(),
                        scope,
                    )
                });
            (report, findings)
        },
    )?;
    if session
        .check_failures()
        .iter()
        .any(|failure| failure.consumer == "queues")
    {
        report.check.clear();
        findings = Default::default();
    }
    Ok((report, findings))
}

pub(super) fn analyze(
    root: &Path,
    tsconfig_catalog: &crate::codebase::ts_resolver::TsConfigCatalog,
    config: &NoMistakesConfig,
    filters: &[String],
    shared: &crate::codebase::check_facts::CheckFactMap,
    session: &crate::codebase::analysis_session::AnalysisSession,
) -> anyhow::Result<ProjectReport> {
    let mut report = analyze_with(
        root,
        tsconfig_catalog,
        config,
        Selection {
            filters,
            report_empty_globs: true,
        },
        shared,
        session,
        build_report,
    )?;
    if session.partial_checks_enabled()
        && session
            .check_failures()
            .iter()
            .any(|failure| failure.consumer == "queues")
    {
        report.check.clear();
    }
    Ok(report)
}

pub(super) fn analyze_with<T>(
    root: &Path,
    tsconfig_catalog: &crate::codebase::ts_resolver::TsConfigCatalog,
    config: &NoMistakesConfig,
    selection: Selection<'_>,
    shared: &crate::codebase::check_facts::CheckFactMap,
    session: &crate::codebase::analysis_session::AnalysisSession,
    builder: impl FnOnce(
        &Path,
        Vec<super::InternalProducer>,
        Vec<super::InternalWorker>,
        &std::collections::HashMap<std::path::PathBuf, super::FileFacts>,
        &ConfiguredTestScope,
    ) -> T,
) -> anyhow::Result<T> {
    let root = root.canonicalize().unwrap_or_else(|_| root.to_path_buf());
    let root = root.as_path();
    let filter = build_filter(selection.filters)?;
    let queue_inputs = shared.queue_source_files();
    let parse_failures = queue_inputs
        .as_deref()
        .unwrap_or_default()
        .iter()
        .filter_map(|path| match shared.ts.get(path) {
            None => Some((
                path.clone(),
                format!("missing prepared queue source facts for {}", path.display()),
            )),
            Some(facts) => facts
                .parse_error
                .as_ref()
                .map(|error| {
                    (
                        path.clone(),
                        no_mistakes_ts_facts::syntax_error::located(path.display(), error),
                    )
                })
                .or_else(|| {
                    facts.ts.queue_project.is_none().then(|| {
                        (
                            path.clone(),
                            format!("missing prepared queue facts for {}", path.display()),
                        )
                    })
                }),
        })
        .collect();
    super::super::outcomes::record_source_failures(
        session,
        queue_inputs.unwrap_or_default(),
        parse_failures,
    )?;
    let mut facts = queue_project_facts_from_shared(shared, filter.as_ref(), root);
    let visible_files: crate::fx::PathSet = shared.files().iter().cloned().collect();
    let scoped_resolver = crate::codebase::ts_resolver::ScopedImportResolver::new_in_session(
        tsconfig_catalog,
        &visible_files,
        session,
    )
    .with_queue_compatibility(root);
    let workspace = if session.existing_sources_for(root).is_some() {
        session.workspace(root)
    } else {
        std::sync::Arc::new(
            crate::codebase::package_analysis::load_indexed_from_files(root, shared.files())
                .unwrap_or_default(),
        )
    };
    let resolver = crate::codebase::ts_resolver::WorkspaceFallbackResolver::new(
        &scoped_resolver,
        &workspace,
        &visible_files,
    );
    if selection.report_empty_globs {
        crate::queue::globs::record_unmatched_globs(root, config, session, &mut facts);
    }
    crate::queue::job_options::stamp(&mut facts, &config.queues);
    let (lang_producers, lang_workers) =
        crate::queue::lang::language_queue_sites(root, session, config, filter.as_ref())?;
    let mut test_scope = ConfiguredTestScope::from_session(root, config, shared.files(), session);
    test_scope.audit = crate::codebase::rules::allow_audit::queues::prepare(config);
    let report = resolve_queue_relationships_with_resolver(
        root,
        &facts,
        &resolver,
        &test_scope,
        |root, mut producers, mut workers, facts| {
            producers.extend(lang_producers);
            workers.extend(lang_workers);
            builder(root, producers, workers, facts, &test_scope)
        },
    );
    Ok(report)
}

#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
mod tests;
