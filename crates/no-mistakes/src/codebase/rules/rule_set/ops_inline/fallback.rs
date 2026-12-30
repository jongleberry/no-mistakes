//! Fallback stubs used only when `no-mistakes-core` library tests run without the facade.

use super::OpsInlineRules;
use crate::codebase::analysis_session::AnalysisSession;
use crate::codebase::ts_source::{SourceStore, VisiblePathSnapshot};
use crate::config::v2::{schema::RuleDef, NoMistakesConfig};
use anyhow::Result;
use no_mistakes_rule_kernel::file_diagnostics::AnalysisDiagnostics;
use std::path::{Path, PathBuf};

fn noop_validate(_: &RuleDef) -> Result<()> {
    Ok(())
}

fn noop_validate_with_root(_: &RuleDef, _: &Path) -> Result<()> {
    Ok(())
}

fn noop_diagnostics_sources(
    _: &Path,
    _: &NoMistakesConfig,
    _: &[PathBuf],
    _: &SourceStore,
    _: bool,
) -> Result<AnalysisDiagnostics> {
    Ok(AnalysisDiagnostics::default())
}

fn noop_diagnostics_prepared(
    _: &Path,
    _: &NoMistakesConfig,
    _: &[PathBuf],
    _: &SourceStore,
    _: Option<&AnalysisSession>,
    _: bool,
) -> Result<AnalysisDiagnostics> {
    Ok(AnalysisDiagnostics::default())
}

fn noop_shellcheck_diagnostics(
    _: &Path,
    _: &NoMistakesConfig,
    _: &[PathBuf],
    _: &SourceStore,
    _: &VisiblePathSnapshot,
    _: bool,
) -> Result<AnalysisDiagnostics> {
    Ok(AnalysisDiagnostics::default())
}

pub(in super::super) static CORE_FALLBACK: OpsInlineRules = OpsInlineRules {
    shellcheck_validate: noop_validate_with_root,
    shellcheck_diagnostics: noop_shellcheck_diagnostics,
    no_raw_ephemeral_port_validate: noop_validate,
    no_raw_ephemeral_port_diagnostics: noop_diagnostics_sources,
    no_git_identity_mutation_validate: noop_validate,
    no_git_identity_mutation_diagnostics: noop_diagnostics_prepared,
    no_sparse_checkout_validate: noop_validate,
    no_sparse_checkout_diagnostics: noop_diagnostics_prepared,
    version_pin_consistency_validate: noop_validate,
    version_pin_consistency_diagnostics: noop_diagnostics_sources,
    terraform_iam_diagnostics: noop_diagnostics_prepared,
};
