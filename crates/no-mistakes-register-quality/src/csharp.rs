pub mod max_lines_per_file;
pub mod no_async_void_delegate;

use anyhow::Result;
use no_mistakes_core::codebase::rules::rule_set::CsharpQualityRules;
use no_mistakes_core::config::v2::schema::RuleDef;
use std::path::Path;

pub(crate) static RULES: CsharpQualityRules = CsharpQualityRules {
    validate_max_lines_per_file,
    validate_no_async_void_delegate,
    max_lines_check: max_lines_per_file::check,
    max_lines_diagnostics: max_lines_per_file::diagnostics_with_files_and_sources,
    no_async_void_delegate_diagnostics: no_async_void_delegate::diagnostics_with_files_and_sources,
};

fn validate_max_lines_per_file(rule: &RuleDef, root: &Path) -> Result<()> {
    max_lines_per_file::prepared::PreparedRule::new(&rule.strict_rule_options()?, root, &[])
        .map(drop)
}

fn validate_no_async_void_delegate(rule: &RuleDef) -> Result<()> {
    no_async_void_delegate::compile_options(rule.strict_rule_options()?).map(drop)
}
