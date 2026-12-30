use super::{DiagnosticsRule, StandaloneQualityRule, ValidateRuleOptions};
use crate::config::v2::schema::RuleDef;
use anyhow::Result;
use std::path::Path;

pub type ValidateCsharpWithRoot = fn(&RuleDef, &Path) -> Result<()>;

pub struct CsharpQualityRules {
    pub validate_max_lines_per_file: ValidateCsharpWithRoot,
    pub validate_no_async_void_delegate: ValidateRuleOptions,
    pub max_lines_check: StandaloneQualityRule,
    pub max_lines_diagnostics: DiagnosticsRule,
    pub no_async_void_delegate_diagnostics: DiagnosticsRule,
}
