use super::rule_set;
use crate::codebase::analysis_session::AnalysisSession;
use crate::codebase::ts_source::SourceStore;
use crate::config::v2::NoMistakesConfig;
use anyhow::Result;
use no_mistakes_rule_kernel::file_diagnostics::AnalysisDiagnostics;
use std::path::{Path, PathBuf};

pub const RULE_ID: &str = "swift-viewmodel-main-actor";

super::prepared_source_rule_entrypoints!();

#[doc(hidden)]
pub fn diagnostics_prepared(
    root: &Path,
    config: &NoMistakesConfig,
    all_files: &[PathBuf],
    sources: &SourceStore,
    session: Option<&AnalysisSession>,
    defer_suppression: bool,
) -> Result<AnalysisDiagnostics> {
    if config.rule_applications(RULE_ID).is_empty() {
        return Ok(AnalysisDiagnostics::default());
    }
    (rule_set::quality()
        .swift
        .viewmodel_main_actor_diagnostics_prepared)(
        root,
        config,
        all_files,
        sources,
        session,
        defer_suppression,
    )
}
