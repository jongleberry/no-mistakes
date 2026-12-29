pub(crate) mod export_target_prefix;
pub(crate) mod required_fields;
pub(crate) mod rust_combined;
pub(crate) mod structured_config_policy;

use anyhow::Result;
use no_mistakes_core::codebase::rules::rule_set::RustManifestQualityRules;
use no_mistakes_core::config::v2::schema::RuleDef;

pub(crate) static RULES: RustManifestQualityRules = RustManifestQualityRules {
    validate_rust_source,
    validate_structured_config_policy,
    validate_package_json_export_target_prefix,
    validate_package_json_required_fields,
    rust_standalone_check: rust_combined::standalone::check,
    rust_diagnostics: rust_combined::diagnostics_with_files_and_sources,
    rust_diagnostics_with_parser: rust_combined::diagnostics_with_parser,
    structured_config_policy_diagnostics:
        structured_config_policy::diagnostics_with_files_and_sources,
    package_json_export_target_prefix_check: export_target_prefix::check,
    package_json_export_target_prefix_diagnostics:
        export_target_prefix::diagnostics_with_files_and_sources,
    package_json_required_fields_diagnostics: required_fields::diagnostics_with_files_and_sources,
};

fn validate_rust_source(rule: &RuleDef) -> Result<()> {
    rule.strict_rule_options::<rust_combined::Options>()
        .map(drop)
}

fn validate_structured_config_policy(rule: &RuleDef) -> Result<()> {
    let options: no_mistakes_rules_quality::structured_config_policy::Options =
        rule.strict_rule_options()?;
    options.validate()
}

fn validate_package_json_export_target_prefix(rule: &RuleDef) -> Result<()> {
    rule.strict_rule_options::<no_mistakes_rules_quality::package_json_export_target_prefix::Options>()
        .map(drop)
}

fn validate_package_json_required_fields(rule: &RuleDef) -> Result<()> {
    rule.strict_rule_options::<no_mistakes_rules_quality::package_json_required_fields::Options>()
        .map(drop)
}
