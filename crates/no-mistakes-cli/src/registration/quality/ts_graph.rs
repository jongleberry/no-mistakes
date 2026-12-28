pub(crate) mod csp_allowed_origins;
pub(crate) mod required_companion_imports;

use anyhow::Result;
use no_mistakes_core::codebase::rules::rule_set::TsGraphQualityRules;
use no_mistakes_core::config::v2::schema::RuleDef;

pub(crate) static RULES: TsGraphQualityRules = TsGraphQualityRules {
    validate_csp_allowed_origins,
    csp_collect_for_plan: csp_allowed_origins::collect_for_plan,
    csp_required_files: csp_allowed_origins::required_files,
    csp_diagnostics_prepared: csp_allowed_origins::diagnostics_prepared,
    required_companion_imports_findings: required_companion_imports::findings,
};

fn validate_csp_allowed_origins(rule: &RuleDef) -> Result<()> {
    csp_allowed_origins::options::validate_options(&rule.strict_rule_options()?).map(drop)
}
