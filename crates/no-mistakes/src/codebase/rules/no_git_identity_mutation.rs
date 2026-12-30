use crate::codebase::analysis_session::AnalysisSession;
use crate::codebase::ts_source::SourceStore;
use crate::config::v2::{schema::RuleDef, NoMistakesConfig};
use anyhow::Result;
use no_mistakes_rule_kernel::file_diagnostics::AnalysisDiagnostics;
use std::path::{Path, PathBuf};

pub const RULE_ID: &str = "no-git-identity-mutation";

pub(crate) fn validate_rule(rule: &RuleDef) -> Result<()> {
    (super::rule_set::ops_inline().no_git_identity_mutation_validate)(rule)
}

super::source_rule_entrypoints!();

// The raw rule API leaves directive suppression to its caller.
pub(crate) fn check_with_files_and_sources(
    root: &Path,
    config: &NoMistakesConfig,
    files: &[PathBuf],
    sources: &SourceStore,
) -> Result<Vec<super::RuleFinding>> {
    diagnostics_prepared(root, config, files, sources, None, true).map(|result| result.findings)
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
    (super::rule_set::ops_inline().no_git_identity_mutation_diagnostics)(
        root,
        config,
        files,
        sources,
        session,
        defer_suppression,
    )
}
