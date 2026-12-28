use crate::codebase::analysis_session::AnalysisSession;
use crate::codebase::ts_source::SourceStore;
use crate::config::v2::{schema::RuleDef, NoMistakesConfig};
use anyhow::Result;
use no_mistakes_rule_kernel::file_diagnostics::AnalysisDiagnostics;
use no_mistakes_rule_kernel::finding::RuleFinding;
pub use no_mistakes_testing_engine::ids::TEST_NO_SKIPS as RULE_ID;
pub use no_mistakes_testing_engine::test_no_skips::is_native_source;
use std::path::{Path, PathBuf};

#[doc(hidden)]
pub fn validate_include(rule: &RuleDef) -> Result<()> {
    anyhow::ensure!(
        !rule.include.is_empty(),
        "{RULE_ID} requires a rule-level include listing the native test files to check"
    );
    Ok(())
}

pub fn check_with_files(
    root: &Path,
    config: &NoMistakesConfig,
    files: &[PathBuf],
) -> Result<Vec<RuleFinding>> {
    let sources = super::source_store_for_files(files);
    check_prepared(root, config, files, &sources, None, false)
}

#[doc(hidden)]
pub fn check_prepared(
    root: &Path,
    config: &NoMistakesConfig,
    files: &[PathBuf],
    sources: &SourceStore,
    session: Option<&AnalysisSession>,
    defer_suppression: bool,
) -> Result<Vec<RuleFinding>> {
    diagnostics_prepared(root, config, files, sources, session, defer_suppression)
        .map(|diagnostics| diagnostics.findings)
}

#[doc(hidden)]
pub fn diagnostics_prepared(
    root: &Path,
    config: &NoMistakesConfig,
    files: &[PathBuf],
    sources: &SourceStore,
    session: Option<&AnalysisSession>,
    defer_suppression: bool,
) -> Result<AnalysisDiagnostics> {
    (super::rule_set::testing()
        .test_no_skips
        .diagnostics_prepared)(root, config, files, sources, session, defer_suppression)
}
