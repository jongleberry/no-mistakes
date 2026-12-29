use super::{DiagnosticsRule, PreparedSourcesRule, StandaloneQualityRule, ValidateRuleOptions};
use crate::config::v2::schema::RuleDef;
use anyhow::Result;
use std::path::{Path, PathBuf};

pub type ExplicitInputs = fn(&Path, &RuleDef) -> Result<Vec<PathBuf>>;
pub type OptionalPathOption = fn(&RuleDef) -> Result<Option<PathBuf>>;

pub struct PackageConfigQualityRules {
    pub validate_config_path_references: ValidateRuleOptions,
    pub validate_nested_workspace_coverage: ValidateRuleOptions,
    pub validate_no_exact_versions: ValidateRuleOptions,
    pub validate_registry_only: ValidateRuleOptions,
    pub validate_workspace_coverage: ValidateRuleOptions,
    pub validate_pnpm_release_age_policy: ValidateRuleOptions,
    pub registry_only_lockfile: OptionalPathOption,
    pub pnpm_release_age_explicit_inputs: ExplicitInputs,
    pub config_path_references_diagnostics: DiagnosticsRule,
    pub nested_workspace_coverage_check: PreparedSourcesRule,
    pub no_exact_versions_check: StandaloneQualityRule,
    pub no_exact_versions_diagnostics: DiagnosticsRule,
    pub registry_only_check: StandaloneQualityRule,
    pub registry_only_diagnostics: DiagnosticsRule,
    pub workspace_coverage_diagnostics: DiagnosticsRule,
    pub pnpm_overrides_ban_check: StandaloneQualityRule,
    pub pnpm_overrides_ban_diagnostics: DiagnosticsRule,
    pub pnpm_release_age_policy_diagnostics: DiagnosticsRule,
}
