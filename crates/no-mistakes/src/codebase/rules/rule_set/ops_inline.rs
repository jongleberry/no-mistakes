//! Shell, git, version-pin, ephemeral-port, and Terraform ops rules above `no-mistakes-core`.

use crate::codebase::analysis_session::AnalysisSession;
use crate::codebase::ts_source::{SourceStore, VisiblePathSnapshot};
use crate::config::v2::{schema::RuleDef, NoMistakesConfig};
use anyhow::Result;
use no_mistakes_rule_kernel::file_diagnostics::AnalysisDiagnostics;
use std::path::{Path, PathBuf};

mod fallback;
pub(super) use fallback::CORE_FALLBACK;

pub type DiagnosticsWithSources =
    fn(&Path, &NoMistakesConfig, &[PathBuf], &SourceStore, bool) -> Result<AnalysisDiagnostics>;

pub type DiagnosticsPrepared = fn(
    &Path,
    &NoMistakesConfig,
    &[PathBuf],
    &SourceStore,
    Option<&AnalysisSession>,
    bool,
) -> Result<AnalysisDiagnostics>;

pub type ShellcheckDiagnostics = fn(
    &Path,
    &NoMistakesConfig,
    &[PathBuf],
    &SourceStore,
    &VisiblePathSnapshot,
    bool,
) -> Result<AnalysisDiagnostics>;

pub struct OpsInlineRules {
    pub shellcheck_validate: fn(&RuleDef, &Path) -> Result<()>,
    pub shellcheck_diagnostics: ShellcheckDiagnostics,
    pub no_raw_ephemeral_port_validate: fn(&RuleDef) -> Result<()>,
    pub no_raw_ephemeral_port_diagnostics: DiagnosticsWithSources,
    pub no_git_identity_mutation_validate: fn(&RuleDef) -> Result<()>,
    pub no_git_identity_mutation_diagnostics: DiagnosticsPrepared,
    pub no_sparse_checkout_validate: fn(&RuleDef) -> Result<()>,
    pub no_sparse_checkout_diagnostics: DiagnosticsPrepared,
    pub version_pin_consistency_validate: fn(&RuleDef) -> Result<()>,
    pub version_pin_consistency_diagnostics: DiagnosticsWithSources,
    pub terraform_iam_diagnostics: DiagnosticsPrepared,
}
