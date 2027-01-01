use crate::codebase::ts_source::SourceStore;
use crate::config::v2::{schema::RuleDef, NoMistakesConfig};
use anyhow::Result;
use no_mistakes_rule_kernel::file_diagnostics::AnalysisDiagnostics;
use no_mistakes_rule_kernel::finding::RuleFinding;
use std::path::{Path, PathBuf};

pub const RULE_ID: &str = "tsconfig-alias-folder-mapping";

pub(crate) fn validate_rule(rule: &RuleDef) -> Result<()> {
    (super::rule_set::graph_policy()
        .boundary
        .tsconfig_alias_validate)(rule)
}

pub fn check(root: &Path, config: &NoMistakesConfig) -> Result<Vec<RuleFinding>> {
    (super::rule_set::graph_policy()
        .boundary
        .tsconfig_alias_check)(root, config)
}

/// Both channels of the rule: a base that was not read follows `options.unanalyzable`.
pub fn diagnostics_with_files_and_sources(
    root: &Path,
    config: &NoMistakesConfig,
    files: &[PathBuf],
    sources: &SourceStore,
    defer_suppression: bool,
) -> Result<AnalysisDiagnostics> {
    (super::rule_set::graph_policy()
        .boundary
        .tsconfig_alias_diagnostics)(root, config, files, sources, defer_suppression)
}

/// Check using a pre-discovered file list — tsconfig is read directly regardless.
pub(crate) fn check_with_files(
    root: &Path,
    config: &NoMistakesConfig,
    _files: &[PathBuf],
) -> Result<Vec<RuleFinding>> {
    check(root, config)
}
