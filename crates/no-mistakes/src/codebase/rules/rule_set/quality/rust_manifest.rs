use super::{StandaloneQualityRule, ValidateRuleOptions};
use crate::codebase::ts_source::SourceStore;
use crate::config::v2::NoMistakesConfig;
use anyhow::Result;
use no_mistakes_rule_kernel::file_diagnostics::AnalysisDiagnostics;
use no_mistakes_rule_kernel::finding::RuleFinding;
use std::path::{Path, PathBuf};

pub type DiagnosticsRule =
    fn(&Path, &NoMistakesConfig, &[PathBuf], &SourceStore, bool) -> Result<AnalysisDiagnostics>;
pub type RustParserFn<'a> = &'a (dyn Fn(&str) -> syn::Result<syn::File> + Sync);
pub type RustDiagnosticsWithParser = fn(
    &Path,
    &NoMistakesConfig,
    &[PathBuf],
    &SourceStore,
    bool,
    RustParserFn<'_>,
) -> Result<AnalysisDiagnostics>;

pub struct RustManifestQualityRules {
    pub validate_rust_source: ValidateRuleOptions,
    pub validate_structured_config_policy: ValidateRuleOptions,
    pub validate_package_json_export_target_prefix: ValidateRuleOptions,
    pub validate_package_json_required_fields: ValidateRuleOptions,
    pub rust_standalone_check: fn(&Path, &NoMistakesConfig, &str) -> Result<Vec<RuleFinding>>,
    pub rust_diagnostics: DiagnosticsRule,
    pub rust_diagnostics_with_parser: RustDiagnosticsWithParser,
    pub structured_config_policy_diagnostics: DiagnosticsRule,
    pub package_json_export_target_prefix_check: StandaloneQualityRule,
    pub package_json_export_target_prefix_diagnostics: DiagnosticsRule,
    pub package_json_required_fields_diagnostics: DiagnosticsRule,
}
