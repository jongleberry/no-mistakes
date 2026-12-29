use super::{rule_set, RUST_MAX_LINES_PER_FILE, RUST_NO_INLINE_ALLOWS, RUST_NO_INLINE_TESTS};
use crate::codebase::ts_source::SourceStore;
use crate::config::v2::NoMistakesConfig;
use anyhow::Result;
use no_mistakes_rule_kernel::file_diagnostics::AnalysisDiagnostics;
use no_mistakes_rule_kernel::finding::RuleFinding;
use std::path::{Path, PathBuf};

fn any_enabled(config: &NoMistakesConfig) -> bool {
    [
        RUST_MAX_LINES_PER_FILE,
        RUST_NO_INLINE_ALLOWS,
        RUST_NO_INLINE_TESTS,
    ]
    .into_iter()
    .any(|rule_id| !config.rule_applications(rule_id).is_empty())
}

pub(crate) fn check_with_files_sources_and_deferred_suppression(
    root: &Path,
    config: &NoMistakesConfig,
    all_files: &[PathBuf],
    sources: &SourceStore,
    defer_suppression: bool,
) -> Result<Vec<RuleFinding>> {
    diagnostics_with_files_and_sources(root, config, all_files, sources, defer_suppression)
        .map(|output| output.findings)
}

#[doc(hidden)]
pub fn diagnostics_with_files_and_sources(
    root: &Path,
    config: &NoMistakesConfig,
    all_files: &[PathBuf],
    sources: &SourceStore,
    defer_suppression: bool,
) -> Result<AnalysisDiagnostics> {
    if !any_enabled(config) {
        return Ok(AnalysisDiagnostics::default());
    }
    (rule_set::quality().rust_manifest.rust_diagnostics)(
        root,
        config,
        all_files,
        sources,
        defer_suppression,
    )
}

#[cfg(any(test, feature = "test-support"))]
pub(crate) fn diagnostics_with_parser(
    root: &Path,
    config: &NoMistakesConfig,
    all_files: &[PathBuf],
    sources: &SourceStore,
    defer_suppression: bool,
    parse: impl Fn(&str) -> syn::Result<syn::File> + Sync,
) -> Result<AnalysisDiagnostics> {
    if !any_enabled(config) {
        return Ok(AnalysisDiagnostics::default());
    }
    (rule_set::quality()
        .rust_manifest
        .rust_diagnostics_with_parser)(root, config, all_files, sources, defer_suppression, &parse)
}
