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

#[doc(hidden)]
macro_rules! registered_metrics_rule_entrypoints {
    ($field:ident) => {
        pub fn check_with_files(
            root: &Path,
            config: &NoMistakesConfig,
            files: &[PathBuf],
        ) -> Result<Vec<no_mistakes_rule_kernel::finding::RuleFinding>> {
            diagnostics_with_files(root, config, files).map(|diagnostics| diagnostics.findings)
        }

        #[doc(hidden)]
        pub fn diagnostics_with_files(
            root: &Path,
            config: &NoMistakesConfig,
            files: &[PathBuf],
        ) -> Result<AnalysisDiagnostics> {
            super::quality_metrics::diagnostics_with_files(root, config, files, diagnostics_prepared)
        }

        #[doc(hidden)]
        pub fn diagnostics_prepared(
            root: &Path,
            config: &NoMistakesConfig,
            files: &[PathBuf],
            facts: Option<&CheckFactMap>,
            sources: &SourceStore,
            session: Option<&AnalysisSession>,
            defer_suppression: bool,
        ) -> Result<AnalysisDiagnostics> {
            if config.rule_applications(RULE_ID).is_empty() {
                return Ok(AnalysisDiagnostics::default());
            }
            (super::rule_set::quality().metrics.$field)(
                root,
                config,
                files,
                facts,
                sources,
                session,
                defer_suppression,
            )
        }
    };
}
pub(crate) use registered_metrics_rule_entrypoints;
