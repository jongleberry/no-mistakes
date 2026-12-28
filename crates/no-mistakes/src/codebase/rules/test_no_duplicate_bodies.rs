use crate::codebase::analysis_session::AnalysisSession;
use crate::codebase::check_facts::{CheckFactMap, CheckFactPlan};
use crate::codebase::ts_source::SourceStore;
use crate::config::v2::NoMistakesConfig;
use anyhow::Result;
use no_mistakes_rule_kernel::file_diagnostics::AnalysisDiagnostics;
use no_mistakes_rule_kernel::finding::RuleFinding;
pub use no_mistakes_testing_engine::ids::TEST_NO_DUPLICATE_BODIES as RULE_ID;
pub(crate) use no_mistakes_testing_engine::test_no_duplicate_bodies::{baseline, TestBody};
use std::{
    path::{Path, PathBuf},
    sync::Arc,
};

#[doc(hidden)]
pub mod project_paths;
#[doc(hidden)]
pub mod selection;
#[doc(hidden)]
pub use project_paths::is_external_project_key;
#[doc(hidden)]
pub use selection::TestBodySelection;

pub fn check_with_files(
    root: &Path,
    config: &NoMistakesConfig,
    files: &[PathBuf],
) -> Result<Vec<RuleFinding>> {
    let sources = super::source_store_for_files(files);
    let selection = TestBodySelection::prepare(root, config, files, &sources)?;
    let mut plan = CheckFactPlan::default();
    selection.configure_plan(&mut plan);
    let selected_paths = selection.paths.iter().cloned().collect::<Vec<_>>();
    crate::ast::with_request_parse_cache(|| {
        crate::ast::with_token_paths(Arc::clone(&selection.paths), || {
            let facts = crate::codebase::check_facts::collect_check_facts_with_graph_files_playwright_and_sources(
                root,
                selected_paths.clone(),
                Vec::new(),
                plan,
                None,
                Arc::clone(&sources),
            );
            check_prepared(
                root,
                config,
                &selected_paths,
                Some(&facts),
                &sources,
                None,
                false,
            )
        })
    })
}

#[doc(hidden)]
pub fn check_prepared(
    root: &Path,
    config: &NoMistakesConfig,
    files: &[PathBuf],
    facts: Option<&CheckFactMap>,
    sources: &SourceStore,
    session: Option<&AnalysisSession>,
    defer_suppression: bool,
) -> Result<Vec<RuleFinding>> {
    diagnostics_prepared(
        root,
        config,
        files,
        facts,
        sources,
        session,
        defer_suppression,
    )
    .map(|diagnostics| diagnostics.findings)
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
    (super::rule_set::testing()
        .test_no_duplicate_bodies
        .diagnostics_prepared)(
        root,
        config,
        files,
        facts,
        sources,
        session,
        defer_suppression,
    )
}
