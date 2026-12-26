use crate::codebase::analysis_session::AnalysisSession;
use crate::codebase::check_facts::{
    collect_check_facts_with_graph_files_playwright_and_sources, CheckFactMap, CheckFactPlan,
};
use crate::codebase::ts_source::SourceStore;
use crate::config::v2::NoMistakesConfig;
use anyhow::Result;
use no_mistakes_rule_kernel::file_diagnostics::AnalysisDiagnostics;
use std::path::{Path, PathBuf};
use std::sync::Arc;

type EvaluateMetrics = fn(
    &Path,
    &NoMistakesConfig,
    &[PathBuf],
    Option<&CheckFactMap>,
    &SourceStore,
    Option<&AnalysisSession>,
    bool,
) -> Result<AnalysisDiagnostics>;

pub(super) fn diagnostics_with_files(
    root: &Path,
    config: &NoMistakesConfig,
    files: &[PathBuf],
    evaluate: EvaluateMetrics,
) -> Result<AnalysisDiagnostics> {
    let session = AnalysisSession::new(None);
    let complexity_paths = super::complexity::required_files(root, config, files, Some(&session))?;
    let sources = super::source_store_for_files(files);
    let facts = collect_check_facts_with_graph_files_playwright_and_sources(
        root,
        complexity_paths.keys().cloned().collect(),
        Vec::new(),
        CheckFactPlan {
            complexity_paths,
            ..Default::default()
        },
        None,
        Arc::clone(&sources),
    );
    evaluate(
        root,
        config,
        files,
        Some(&facts),
        &sources,
        Some(&session),
        false,
    )
}

macro_rules! metric_rule {
    ($id:expr, $evaluate:path $(, $prepare:path)?) => {
        pub fn check_with_files(
            root: &std::path::Path,
            config: &$crate::config::v2::NoMistakesConfig,
            files: &[std::path::PathBuf],
        ) -> anyhow::Result<Vec<no_mistakes_rule_kernel::finding::RuleFinding>> {
            super::quality_metrics::diagnostics_with_files(
                root,
                config,
                files,
                diagnostics_prepared,
            )
            .map(|diagnostics| diagnostics.findings)
        }

        #[doc(hidden)]
        pub fn diagnostics_prepared(
            root: &std::path::Path,
            config: &$crate::config::v2::NoMistakesConfig,
            files: &[std::path::PathBuf],
            facts: Option<&$crate::codebase::check_facts::CheckFactMap>,
            sources: &$crate::codebase::ts_source::SourceStore,
            session: Option<&$crate::codebase::analysis_session::AnalysisSession>,
            defer_suppression: bool,
        ) -> anyhow::Result<no_mistakes_rule_kernel::file_diagnostics::AnalysisDiagnostics> {
            let root = $crate::codebase::ts_resolver::normalize_path(root);
            // Share optional pass-local inputs across concurrent applications.
            $(let facts = &$prepare(facts);)?
            super::file_diagnostics::collect_prepared_applications(
                $id,
                &root,
                config.rule_applications($id),
                sources,
                session,
                defer_suppression,
                |rule| $evaluate(&root, config, files, facts, sources, session, rule),
            )
        }
    };
}

pub(super) use metric_rule;
