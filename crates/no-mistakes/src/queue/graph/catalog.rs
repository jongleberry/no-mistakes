use super::{
    build_filter, build_report, queue_project_facts_from_shared,
    resolve_queue_relationships_with_resolver, ConfiguredTestScope, ProjectReport,
};
use crate::config::v2::NoMistakesConfig;
use crate::queue::outcomes;
use crate::queue::unread::{self, UnreadOutcome};
use std::path::Path;
use std::sync::atomic::Ordering;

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
    let ((mut report, mut findings), unread) = analyze_with(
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
    unread.apply(&mut report);
    if !session.check_consumer_ready("queues") {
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
    let (mut report, unread) = analyze_with(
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
    unread.apply(&mut report);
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
) -> anyhow::Result<(T, UnreadOutcome)> {
    let root = root.canonicalize().unwrap_or_else(|_| root.to_path_buf());
    let root = root.as_path();
    let filter = build_filter(selection.filters)?;
    let queue_inputs = shared.queue_source_files().unwrap_or_default();
    let unread = unread::collect(shared, &queue_inputs);
    let partial = session.partial_checks_enabled();
    if !partial {
        outcomes::record_source_failures(
            session,
            queue_inputs.iter().cloned(),
            unread::failures(&unread),
        )?;
    }
    // A `.js`, `.mjs` or `.cjs` file is parsed with JSX by the shared parser,
    // so a file that failed here failed for another reason. It is not parsed again.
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
    let lang = crate::queue::lang::language_queue_sites(root, session, config, filter.as_ref())?;
    let unread = unread::with_source_failures(unread, lang.failures);
    let mut test_scope = ConfiguredTestScope::from_session(root, config, shared.files(), session);
    test_scope.audit = crate::codebase::rules::allow_audit::queues::prepare(config);
    let extracted = &facts;
    let (report, unread) = resolve_queue_relationships_with_resolver(
        root,
        extracted,
        &resolver,
        &test_scope,
        |root, mut producers, mut workers, facts| {
            let unread = UnreadOutcome::judge(
                root,
                config,
                session,
                unread,
                (extracted, facts),
                (&resolver, &test_scope),
            );
            if let Some(audit) = test_scope.audit.as_ref().filter(|_| !unread.is_empty()) {
                // An unread file can be the one that an allow entry covers.
                audit.incomplete.store(true, Ordering::Relaxed);
            }
            producers.extend(lang.producers);
            workers.extend(lang.workers);
            (
                builder(root, producers, workers, facts, &test_scope),
                unread,
            )
        },
    );
    if partial {
        unread.record(session, queue_inputs)?;
    }
    Ok((report, unread))
}

#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
mod tests;
