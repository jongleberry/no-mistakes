//! Fallback stubs used only when `no-mistakes-core` library tests run without the facade.

use super::PolicyRules;
use crate::codebase::dependencies::graph::TsFactLookup;
use crate::codebase::ts_resolver::ScopedImportResolver;
use crate::codebase::ts_source::SourceStore;
use crate::config::v2::{schema::RuleDef, NoMistakesConfig};
use anyhow::Result;
use no_mistakes_rule_kernel::file_diagnostics::AnalysisDiagnostics;
use no_mistakes_rule_kernel::finding::RuleFinding;
use std::path::{Path, PathBuf};

fn noop_validate(_: &RuleDef) -> Result<()> {
    Ok(())
}

fn noop_diagnostics(
    _: &Path,
    _: &NoMistakesConfig,
    _: &[PathBuf],
    _: &SourceStore,
    _: bool,
) -> Result<AnalysisDiagnostics> {
    Ok(AnalysisDiagnostics::default())
}

fn noop_production_dep_check(
    _: &Path,
    _: &NoMistakesConfig,
    _: &[PathBuf],
    _: &SourceStore,
    _: Option<&dyn TsFactLookup>,
    _: &ScopedImportResolver<'_>,
) -> Result<Vec<RuleFinding>> {
    Ok(Vec::new())
}

pub(in crate::codebase::rules::rule_set::graph_policy) const CORE_FALLBACK: PolicyRules =
    PolicyRules {
        declared_payload_diagnostics: noop_diagnostics,
        dependency_license_validate: noop_validate,
        dependency_license_diagnostics: noop_diagnostics,
        production_dep_check: noop_production_dep_check,
    };
