mod prepared;
#[doc(hidden)]
pub use prepared::prepare_rust_scans;
pub(crate) use prepared::RustScans;

use super::config::{Language, Options};
use super::RULE_ID;
use crate::codebase::rules::rule_set;
use crate::codebase::ts_source::{relative_slash_path, SourceStore};
use crate::config::v2::NoMistakesConfig;
use anyhow::Result;
use no_mistakes_rule_kernel::file_diagnostics::AnalysisDiagnostics;
use no_mistakes_rule_kernel::finding::RuleFinding;
use std::path::{Path, PathBuf};

pub fn check_rust_findings(
    root: &Path,
    config: &NoMistakesConfig,
    all_files: &[PathBuf],
    sources: &SourceStore,
    defer_suppression: bool,
) -> Result<Vec<RuleFinding>> {
    check_rust(root, config, all_files, sources, defer_suppression).map(|out| out.findings)
}

pub fn check_rust(
    root: &Path,
    config: &NoMistakesConfig,
    all_files: &[PathBuf],
    sources: &SourceStore,
    defer_suppression: bool,
) -> Result<AnalysisDiagnostics> {
    (rule_set::testing().test_no_live_repository_scan.check_rust)(
        root,
        config,
        all_files,
        sources,
        defer_suppression,
    )
}

pub fn check_native_findings(
    root: &Path,
    config: &NoMistakesConfig,
    all_files: &[PathBuf],
    sources: &SourceStore,
    defer_suppression: bool,
) -> Result<Vec<RuleFinding>> {
    check_native(root, config, all_files, sources, defer_suppression).map(|out| out.findings)
}

pub fn check_native(
    root: &Path,
    config: &NoMistakesConfig,
    all_files: &[PathBuf],
    sources: &SourceStore,
    defer_suppression: bool,
) -> Result<AnalysisDiagnostics> {
    (rule_set::testing().test_no_live_repository_scan.check_native)(
        root,
        config,
        all_files,
        sources,
        defer_suppression,
    )
}
