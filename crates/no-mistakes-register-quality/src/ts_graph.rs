pub mod csp_allowed_origins;
pub mod finite_set_consistency;
pub mod query_reached_per_item_languages;
pub(crate) mod required_companion_imports;

use anyhow::Result;
use no_mistakes_core::codebase::rules::rule_set::TsGraphQualityRules;
use no_mistakes_core::config::v2::schema::RuleDef;

pub(crate) static RULES: TsGraphQualityRules = TsGraphQualityRules {
    validate_csp_allowed_origins,
    validate_required_companion_imports,
    csp_collect_for_plan: csp_allowed_origins::collect_for_plan,
    csp_required_files: csp_allowed_origins::required_files,
    csp_diagnostics_prepared: csp_allowed_origins::diagnostics_prepared,
    required_companion_imports_configure_fact_plan:
        required_companion_imports::prepared::configure_fact_plan,
    required_companion_imports_findings: required_companion_imports::findings,
    query_reached_per_item_languages: query_reached_per_item_languages::collect,
    finite_set_consistency_diagnostics: finite_set_consistency::diagnostics_with_lookup,
};

fn validate_csp_allowed_origins(rule: &RuleDef) -> Result<()> {
    csp_allowed_origins::options::validate_options(&rule.strict_rule_options()?).map(drop)
}

fn validate_required_companion_imports(rule: &RuleDef) -> Result<()> {
    required_companion_imports::validate_options(&rule.strict_rule_options()?).map(drop)
}
