use super::{DiagnosticsRule, StandaloneQualityRule, ValidateRuleOptions};
use crate::codebase::analysis_session::AnalysisSession;
use crate::codebase::ts_source::SourceStore;
use crate::config::v2::{schema::RuleDef, NoMistakesConfig};
use anyhow::Result;
use no_mistakes_rule_kernel::file_diagnostics::AnalysisDiagnostics;
use std::path::{Path, PathBuf};

pub type ValidateSwiftWithRoot = fn(&RuleDef, &Path) -> Result<()>;
pub type SwiftDiagnosticsPrepared = fn(
    &Path,
    &NoMistakesConfig,
    &[PathBuf],
    &SourceStore,
    Option<&AnalysisSession>,
    bool,
) -> Result<AnalysisDiagnostics>;

pub struct SwiftQualityRules {
    pub validate_max_lines_per_file: ValidateSwiftWithRoot,
    pub validate_no_raw_print: ValidateRuleOptions,
    pub validate_no_unguarded_darwin_import: ValidateRuleOptions,
    pub validate_viewmodel_main_actor: ValidateRuleOptions,
    pub max_lines_check: StandaloneQualityRule,
    pub max_lines_diagnostics: DiagnosticsRule,
    pub no_raw_print_diagnostics_prepared: SwiftDiagnosticsPrepared,
    pub no_unguarded_darwin_import_diagnostics: DiagnosticsRule,
    pub viewmodel_main_actor_diagnostics_prepared: SwiftDiagnosticsPrepared,
}
