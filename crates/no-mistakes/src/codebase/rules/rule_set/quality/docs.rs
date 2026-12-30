use super::{
    DiagnosticsRule, ExplicitInputs, PreparedFilesRule, StandaloneQualityRule, ValidateRuleOptions,
};
use crate::codebase::analysis_session::AnalysisSession;
use crate::codebase::ts_source::SourceStore;
use crate::config::v2::NoMistakesConfig;
use anyhow::Result;
use no_mistakes_rule_kernel::file_diagnostics::AnalysisDiagnostics;
use std::path::{Path, PathBuf};

pub type DocConsistencyDiagnosticsPrepared = fn(
    &Path,
    &NoMistakesConfig,
    &[PathBuf],
    &SourceStore,
    Option<&AnalysisSession>,
    bool,
) -> Result<AnalysisDiagnostics>;

pub struct DocsQualityRules {
    pub validate_doc_consistency: ValidateRuleOptions,
    pub validate_required_local_docs: ValidateRuleOptions,
    pub validate_required_doc_section: ValidateRuleOptions,
    pub doc_consistency_explicit_inputs: ExplicitInputs,
    pub doc_consistency_diagnostics_prepared: DocConsistencyDiagnosticsPrepared,
    pub required_local_docs_check: StandaloneQualityRule,
    pub required_local_docs_check_with_files: PreparedFilesRule,
    pub required_doc_section_check: StandaloneQualityRule,
    pub required_doc_section_diagnostics: DiagnosticsRule,
}
