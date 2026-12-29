use super::rule_set;
use crate::codebase::analysis_session::AnalysisSession;
use crate::codebase::check_facts::CheckFactMap;
use crate::codebase::ts_source::SourceStore;
use crate::config::v2::NoMistakesConfig;
use anyhow::Result;
use no_mistakes_rule_kernel::file_diagnostics::AnalysisDiagnostics;
use no_mistakes_rule_kernel::finding::RuleFinding;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

pub const RULE_ID: &str = "dynamodb-access-safety";

pub fn required_scans(
    root: &Path,
    config: &NoMistakesConfig,
    files: &[PathBuf],
    sources: &SourceStore,
) -> Result<Arc<BTreeMap<PathBuf, Vec<Vec<String>>>>> {
    if config.rule_applications(RULE_ID).is_empty() {
        return Ok(Arc::default());
    }
    (rule_set::dynamodb().required_scans)(root, config, files, sources)
}

pub(super) fn check_with_files(
    root: &Path,
    config: &NoMistakesConfig,
    files: &[PathBuf],
) -> Result<Vec<RuleFinding>> {
    if config.rule_applications(RULE_ID).is_empty() {
        return Ok(Vec::new());
    }
    (rule_set::dynamodb().safety_check_with_files)(root, config, files)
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
    (rule_set::dynamodb().safety_diagnostics_prepared)(
        root,
        config,
        files,
        facts,
        sources,
        session,
        defer_suppression,
    )
}
