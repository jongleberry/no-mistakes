use super::ValidateRuleOptions;
use crate::codebase::analysis_session::AnalysisSession;
use crate::codebase::check_facts::CheckFactMap;
use crate::codebase::rules::complexity::ComplexityDemand;
use crate::codebase::ts_source::SourceStore;
use crate::config::v2::NoMistakesConfig;
use anyhow::Result;
use no_mistakes_rule_kernel::file_diagnostics::AnalysisDiagnostics;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

pub type AddComplexityDemands = fn(
    &Path,
    &NoMistakesConfig,
    &[PathBuf],
    Option<&AnalysisSession>,
    &mut BTreeMap<PathBuf, ComplexityDemand>,
) -> Result<()>;

pub type MetricsDiagnosticsPrepared = fn(
    &Path,
    &NoMistakesConfig,
    &[PathBuf],
    Option<&CheckFactMap>,
    &SourceStore,
    Option<&AnalysisSession>,
    bool,
) -> Result<AnalysisDiagnostics>;

pub struct MetricsQualityRules {
    pub validate_complexity: ValidateRuleOptions,
    pub validate_crap: ValidateRuleOptions,
    pub validate_duplication: ValidateRuleOptions,
    pub add_complexity_demands: AddComplexityDemands,
    pub add_crap_demands: AddComplexityDemands,
    pub complexity_diagnostics_prepared: MetricsDiagnosticsPrepared,
    pub crap_diagnostics_prepared: MetricsDiagnosticsPrepared,
    pub duplication_diagnostics_prepared: MetricsDiagnosticsPrepared,
}
