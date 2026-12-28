pub(crate) mod complexity;
pub(crate) mod crap;
pub(crate) mod duplication;

use anyhow::Result;
use no_mistakes_core::codebase::rules::config_diagnostic::ConfigAnchor;
use no_mistakes_core::codebase::rules::rule_set::MetricsQualityRules;
use no_mistakes_core::codebase::ts_source::SourceStore;
use no_mistakes_core::config::v2::schema::RuleDef;
use no_mistakes_rules_quality::complexity::BaselineRows;
use std::path::Path;
use std::sync::Arc;

pub(crate) static RULES: MetricsQualityRules = MetricsQualityRules {
    validate_complexity,
    validate_crap,
    validate_duplication,
    add_complexity_demands: complexity::add_demands,
    add_crap_demands: crap::add_demands,
    complexity_diagnostics_prepared: complexity::diagnostics_prepared,
    crap_diagnostics_prepared: crap::diagnostics_prepared,
    duplication_diagnostics_prepared: duplication::diagnostics_prepared,
};

pub(super) fn baseline_rows(
    root: &Path,
    file: Option<&str>,
    sources: &SourceStore,
) -> Option<BaselineRows> {
    let anchor = ConfigAnchor::baseline(root, file?, sources);
    Some(Arc::new(move |list, index| anchor.row_line(list, index)))
}

fn validate_complexity(rule: &RuleDef) -> Result<()> {
    complexity::options::validate_options(rule.strict_rule_options()?).map(drop)
}

fn validate_crap(rule: &RuleDef) -> Result<()> {
    crap::validate_options(rule.strict_rule_options()?).map(drop)
}

fn validate_duplication(rule: &RuleDef) -> Result<()> {
    no_mistakes_rules_quality::duplication::CompiledDuplicationOptions::compile(
        rule.strict_rule_options()?,
    )
    .map(drop)
}
