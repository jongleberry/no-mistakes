use super::{PreparedFilesRule, PreparedSourcesRule, StandaloneQualityRule, ValidateRuleOptions};

pub struct PathLayoutQualityRules {
    pub validate_banned_paths: ValidateRuleOptions,
    pub validate_banned_renamed_files: ValidateRuleOptions,
    pub validate_file_extension_policy: ValidateRuleOptions,
    pub validate_require_files_in_subdirs: ValidateRuleOptions,
    pub validate_require_test_per_subdir: ValidateRuleOptions,
    pub validate_strict_package_layout: ValidateRuleOptions,
    pub banned_paths_check_with_files: PreparedFilesRule,
    pub banned_renamed_files_check: StandaloneQualityRule,
    pub banned_renamed_files_check_with_files: PreparedFilesRule,
    pub file_extension_policy_check: StandaloneQualityRule,
    pub file_extension_policy_check_with_files_and_sources: PreparedSourcesRule,
    pub require_files_in_subdirs_check: StandaloneQualityRule,
    pub require_files_in_subdirs_check_with_files: PreparedFilesRule,
    pub require_test_per_subdir_check: StandaloneQualityRule,
    pub require_test_per_subdir_check_with_files: PreparedFilesRule,
    pub strict_package_layout_check: StandaloneQualityRule,
    pub strict_package_layout_check_with_files: PreparedFilesRule,
}
