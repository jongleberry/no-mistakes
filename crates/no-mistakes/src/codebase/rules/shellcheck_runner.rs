use crate::codebase::ts_source::{SourceStore, VisiblePathSnapshot};
use crate::config::v2::{schema::RuleDef, NoMistakesConfig};
use anyhow::Result;
use no_mistakes_rule_kernel::file_diagnostics::AnalysisDiagnostics;
use no_mistakes_rule_kernel::finding::RuleFinding;
use std::path::{Path, PathBuf};

pub const RULE_ID: &str = "shellcheck-runner";

pub(crate) fn validate_rule(rule: &RuleDef, root: &Path) -> Result<()> {
    (super::rule_set::ops_inline().shellcheck_validate)(rule, root)
}

#[doc(hidden)]
pub fn diagnostics_with_files_sources_and_snapshot(
    root: &Path,
    config: &NoMistakesConfig,
    all_files: &[PathBuf],
    sources: &SourceStore,
    snapshot: &VisiblePathSnapshot,
    defer_suppression: bool,
) -> Result<AnalysisDiagnostics> {
    (super::rule_set::ops_inline().shellcheck_diagnostics)(
        root,
        config,
        all_files,
        sources,
        snapshot,
        defer_suppression,
    )
}

pub(crate) fn check_with_files(
    root: &Path,
    config: &NoMistakesConfig,
    all_files: &[PathBuf],
) -> Result<Vec<RuleFinding>> {
    let sources = super::source_store_for_files(all_files);
    let snapshot = VisiblePathSnapshot::from_paths(root, all_files);
    check_with_files_sources_and_snapshot(root, config, all_files, &sources, &snapshot)
}

pub(crate) fn check_with_files_sources_and_snapshot(
    root: &Path,
    config: &NoMistakesConfig,
    all_files: &[PathBuf],
    sources: &SourceStore,
    snapshot: &VisiblePathSnapshot,
) -> Result<Vec<RuleFinding>> {
    Ok(diagnostics_with_files_sources_and_snapshot(
        root, config, all_files, sources, snapshot, true,
    )?
    .findings)
}
