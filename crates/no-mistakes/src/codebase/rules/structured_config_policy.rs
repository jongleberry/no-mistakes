use super::rule_set;
use crate::codebase::ts_source::SourceStore;
use crate::config::v2::NoMistakesConfig;
use anyhow::Result;
use no_mistakes_rule_kernel::file_diagnostics::AnalysisDiagnostics;
use std::path::{Path, PathBuf};

pub const RULE_ID: &str = "structured-config-policy";

super::diagnostic_source_rule_entrypoints!();

#[doc(hidden)]
pub fn diagnostics_with_files_and_sources(
    root: &Path,
    config: &NoMistakesConfig,
    all_files: &[PathBuf],
    sources: &SourceStore,
    defer_suppression: bool,
) -> Result<AnalysisDiagnostics> {
    if config.rule_applications(RULE_ID).is_empty() {
        return Ok(AnalysisDiagnostics::default());
    }
    (rule_set::quality()
        .rust_manifest
        .structured_config_policy_diagnostics)(
        root, config, all_files, sources, defer_suppression
    )
}
