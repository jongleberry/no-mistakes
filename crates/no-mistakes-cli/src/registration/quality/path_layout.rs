pub(crate) mod banned_paths;
pub(crate) mod banned_renamed_files;
pub(crate) mod file_extension_policy;
pub(crate) mod require_files_in_subdirs;
pub(crate) mod require_test_per_subdir;
pub(crate) mod strict_package_layout;

use anyhow::Result;
use no_mistakes_core::codebase::rules::rule_set::PathLayoutQualityRules;
use no_mistakes_core::config::v2::schema::RuleDef;
use no_mistakes_rule_kernel::validate_options::{globs, globs_at, option};

pub(crate) static RULES: PathLayoutQualityRules = PathLayoutQualityRules {
    validate_banned_paths,
    validate_banned_renamed_files,
    validate_file_extension_policy,
    validate_require_files_in_subdirs,
    validate_require_test_per_subdir,
    validate_strict_package_layout,
    banned_paths_check_with_files: banned_paths::check_with_files,
    banned_renamed_files_check: banned_renamed_files::check,
    banned_renamed_files_check_with_files: banned_renamed_files::check_with_files,
    file_extension_policy_check: file_extension_policy::check,
    file_extension_policy_check_with_files_and_sources:
        file_extension_policy::check_with_files_and_sources,
    require_files_in_subdirs_check: require_files_in_subdirs::check,
    require_files_in_subdirs_check_with_files: require_files_in_subdirs::check_with_files,
    require_test_per_subdir_check: require_test_per_subdir::check,
    require_test_per_subdir_check_with_files: require_test_per_subdir::check_with_files,
    strict_package_layout_check: strict_package_layout::check,
    strict_package_layout_check_with_files: strict_package_layout::check_with_files,
};

fn validate_banned_paths(rule: &RuleDef) -> Result<()> {
    no_mistakes_rules_quality::banned_paths::compile_bans(&rule.strict_rule_options()?).map(drop)
}

fn validate_banned_renamed_files(rule: &RuleDef) -> Result<()> {
    no_mistakes_rules_quality::banned_renamed_files::matching::compile_basenames(
        &rule.strict_rule_options()?,
    )
    .map(drop)
}

fn validate_file_extension_policy(rule: &RuleDef) -> Result<()> {
    rule.strict_rule_options::<no_mistakes_rules_quality::file_extension_policy::Options>()
        .map(drop)
}

fn validate_require_files_in_subdirs(rule: &RuleDef) -> Result<()> {
    rule.strict_rule_options::<require_files_in_subdirs::Options>()
        .map(drop)
}

fn validate_require_test_per_subdir(rule: &RuleDef) -> Result<()> {
    rule.strict_rule_options::<require_test_per_subdir::Options>()
        .map(drop)
}

fn validate_strict_package_layout(rule: &RuleDef) -> Result<()> {
    let options: no_mistakes_rules_quality::strict_package_layout::Options =
        rule.strict_rule_options()?;
    globs(
        &rule.rule,
        "testFilePatterns",
        &options.test_file_patterns,
        |p| p,
    )?;
    for (index, package) in options.packages.iter().enumerate() {
        globs_at(
            &rule.rule,
            option("packages").index(index).key("testFilePatterns"),
            package.test_file_patterns.as_deref().unwrap_or_default(),
            |p| p,
        )?;
    }
    Ok(())
}
