//! Standalone policy rule hooks registered above `no-mistakes-core`.

use crate::codebase::dependencies::graph::TsFactLookup;
use crate::codebase::ts_resolver::ScopedImportResolver;
use crate::codebase::ts_source::SourceStore;
use crate::config::v2::{schema::RuleDef, NoMistakesConfig};
use anyhow::Result;
use no_mistakes_rule_kernel::file_diagnostics::AnalysisDiagnostics;
use no_mistakes_rule_kernel::finding::RuleFinding;
use std::path::{Path, PathBuf};

mod fallback;
pub(super) use fallback::CORE_FALLBACK;

#[cfg(test)]
mod tests;

pub type DeclaredPayloadDiagnostics =
    fn(&Path, &NoMistakesConfig, &[PathBuf], &SourceStore, bool) -> Result<AnalysisDiagnostics>;

pub type DependencyLicenseDiagnostics =
    fn(&Path, &NoMistakesConfig, &[PathBuf], &SourceStore, bool) -> Result<AnalysisDiagnostics>;

pub type ProductionDepCheck = fn(
    &Path,
    &NoMistakesConfig,
    &[PathBuf],
    &SourceStore,
    Option<&dyn TsFactLookup>,
    &ScopedImportResolver<'_>,
) -> Result<Vec<RuleFinding>>;

pub struct PolicyRules {
    pub declared_payload_diagnostics: DeclaredPayloadDiagnostics,
    pub dependency_license_validate: fn(&RuleDef) -> Result<()>,
    pub dependency_license_diagnostics: DependencyLicenseDiagnostics,
    pub production_dep_check: ProductionDepCheck,
}
