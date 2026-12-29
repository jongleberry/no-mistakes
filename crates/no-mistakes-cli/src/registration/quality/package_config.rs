pub(crate) mod config_path_references;
pub(crate) mod exact_versions;
pub(crate) mod nested_workspace_coverage;
pub(crate) mod pnpm_overrides_ban;
pub(crate) mod pnpm_release_age_policy;
pub(crate) mod registry_only;
pub(crate) mod workspace_coverage;

use anyhow::Result;
use no_mistakes_core::codebase::rules::rule_set::PackageConfigQualityRules;
use no_mistakes_core::config::v2::schema::RuleDef;
use std::path::{Path, PathBuf};

pub(crate) static RULES: PackageConfigQualityRules = PackageConfigQualityRules {
    validate_config_path_references,
    validate_nested_workspace_coverage,
    validate_no_exact_versions,
    validate_registry_only,
    validate_workspace_coverage,
    validate_pnpm_release_age_policy,
    registry_only_lockfile,
    pnpm_release_age_explicit_inputs,
    config_path_references_diagnostics: config_path_references::diagnostics_with_files_and_sources,
    nested_workspace_coverage_check: nested_workspace_coverage::check_with_files_and_sources,
    no_exact_versions_check: exact_versions::check,
    no_exact_versions_diagnostics: exact_versions::diagnostics_with_files_and_sources,
    registry_only_check: registry_only::check,
    registry_only_diagnostics: registry_only::diagnostics_with_files_and_sources,
    workspace_coverage_diagnostics: workspace_coverage::diagnostics_with_files_and_sources,
    pnpm_overrides_ban_check: pnpm_overrides_ban::check,
    pnpm_overrides_ban_diagnostics: pnpm_overrides_ban::diagnostics_with_files_and_sources,
    pnpm_release_age_policy_diagnostics:
        pnpm_release_age_policy::diagnostics_with_files_and_sources,
};

fn validate_config_path_references(rule: &RuleDef) -> Result<()> {
    rule.strict_rule_options::<config_path_references::Options>()?
        .validate()
        .map(drop)
}

fn validate_nested_workspace_coverage(rule: &RuleDef) -> Result<()> {
    rule.strict_rule_options::<nested_workspace_coverage::Options>()
        .map(drop)
}

fn validate_no_exact_versions(rule: &RuleDef) -> Result<()> {
    let options: exact_versions::Options = rule.strict_rule_options()?;
    options.validate()
}

fn validate_registry_only(rule: &RuleDef) -> Result<()> {
    let options: registry_only::Options = rule.strict_rule_options()?;
    options.validate()
}

fn validate_workspace_coverage(rule: &RuleDef) -> Result<()> {
    rule.strict_rule_options::<workspace_coverage::Options>()
        .map(drop)
}

fn validate_pnpm_release_age_policy(rule: &RuleDef) -> Result<()> {
    let options: pnpm_release_age_policy::Options = rule.strict_rule_options()?;
    options.validate()
}

fn registry_only_lockfile(rule: &RuleDef) -> Result<Option<PathBuf>> {
    let options: registry_only::Options = rule.try_rule_options()?;
    Ok(options.lockfile)
}

fn pnpm_release_age_explicit_inputs(root: &Path, rule: &RuleDef) -> Result<Vec<PathBuf>> {
    let options: pnpm_release_age_policy::Options = rule.try_rule_options()?;
    if !options.configured() {
        return Ok(Vec::new());
    }
    Ok([
        options.workspace_yaml,
        options.bunfig_path,
        options.dependabot_path,
        options.lockfile_path,
    ]
    .into_iter()
    .flatten()
    .map(|path| no_mistakes_core::config::resolve(root, Path::new(&path)))
    .collect())
}
