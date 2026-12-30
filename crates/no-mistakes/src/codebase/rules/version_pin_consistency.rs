use crate::codebase::ts_source::SourceStore;
use crate::config::v2::{schema::RuleDef, NoMistakesConfig};
use anyhow::Result;
use no_mistakes_rule_kernel::file_diagnostics::AnalysisDiagnostics;
use std::path::{Path, PathBuf};

pub const RULE_ID: &str = "version-pin-consistency";

pub(crate) fn validate_rule(rule: &RuleDef) -> Result<()> {
    (super::rule_set::ops_inline().version_pin_consistency_validate)(rule)
}

super::diagnostic_source_rule_entrypoints!();

#[doc(hidden)]
pub fn diagnostics_with_files_and_sources(
    root: &Path,
    config: &NoMistakesConfig,
    all_files: &[PathBuf],
    sources: &SourceStore,
    defer_suppression: bool,
) -> Result<AnalysisDiagnostics> {
    (super::rule_set::ops_inline().version_pin_consistency_diagnostics)(
        root,
        config,
        all_files,
        sources,
        defer_suppression,
    )
}
