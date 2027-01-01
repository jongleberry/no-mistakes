use crate::codebase::analysis_session::AnalysisSession;
use crate::codebase::ts_source::SourceStore;
use crate::config::v2::{schema::RuleDef, NoMistakesConfig};
use anyhow::Result;
use no_mistakes_rule_kernel::file_diagnostics::AnalysisDiagnostics;
use std::path::{Path, PathBuf};

pub const RULE_ID: &str = "no-sparse-checkout";

pub(crate) fn validate_rule(rule: &RuleDef) -> Result<()> {
    (super::rule_set::ops_inline().no_sparse_checkout_validate)(rule)
}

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
    (super::rule_set::ops_inline().no_sparse_checkout_diagnostics)(
        root,
        config,
        all_files,
        sources,
        session,
        defer_suppression,
    )
}
