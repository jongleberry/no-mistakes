use super::ValidateRuleOptions;
use crate::codebase::analysis_session::AnalysisSession;
use crate::codebase::check_facts::{CheckFactMap, CheckFactPlan, PreparedCompanionImportPlan};
use crate::codebase::dependencies::graph::TsFactLookup;
use crate::codebase::rules::allow_audit::AllowAudit;
use crate::codebase::ts_source::SourceStore;
use crate::config::v2::{schema::RuleDef, NoMistakesConfig};
use anyhow::Result;
use no_mistakes_rule_kernel::effect_policy::QueryReachedPerItemOptions;
use no_mistakes_rule_kernel::file_diagnostics::AnalysisDiagnostics;
use no_mistakes_rule_kernel::finding::RuleFinding;
use std::any::Any;
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::sync::Arc;

pub type CspCollectForPlan =
    fn(&Path, &str, &oxc_ast::ast::Program<'_>) -> Box<dyn Any + Send + Sync>;

pub type CspRequiredFiles =
    fn(&Path, &NoMistakesConfig, &[PathBuf]) -> Result<Arc<BTreeSet<PathBuf>>>;

pub type CspDiagnosticsPrepared = fn(
    &Path,
    &NoMistakesConfig,
    &[PathBuf],
    Option<&CheckFactMap>,
    &SourceStore,
    Option<&AnalysisSession>,
    bool,
) -> Result<AnalysisDiagnostics>;

pub type RequiredCompanionImportsConfigureFactPlan =
    fn(&Path, &NoMistakesConfig, &[PathBuf], &SourceStore, &mut CheckFactPlan) -> Result<()>;

pub type RequiredCompanionImportsFindings =
    fn(&PreparedCompanionImportPlan, &dyn TsFactLookup, &SourceStore) -> Result<Vec<RuleFinding>>;

pub type QueryReachedPerItemLanguages = fn(
    &Path,
    &NoMistakesConfig,
    &RuleDef,
    &QueryReachedPerItemOptions,
    &AllowAudit,
    &[PathBuf],
    &SourceStore,
) -> Result<Vec<RuleFinding>>;

pub type FiniteSetConsistencyDiagnostics = fn(
    &Path,
    &NoMistakesConfig,
    &[PathBuf],
    &SourceStore,
    Option<&dyn TsFactLookup>,
    bool,
) -> Result<AnalysisDiagnostics>;

pub struct TsGraphQualityRules {
    pub validate_csp_allowed_origins: ValidateRuleOptions,
    pub validate_required_companion_imports: ValidateRuleOptions,
    pub csp_collect_for_plan: CspCollectForPlan,
    pub csp_required_files: CspRequiredFiles,
    pub csp_diagnostics_prepared: CspDiagnosticsPrepared,
    pub required_companion_imports_configure_fact_plan: RequiredCompanionImportsConfigureFactPlan,
    pub required_companion_imports_findings: RequiredCompanionImportsFindings,
    pub query_reached_per_item_languages: QueryReachedPerItemLanguages,
    pub finite_set_consistency_diagnostics: FiniteSetConsistencyDiagnostics,
}
