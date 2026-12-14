pub(crate) use no_mistakes_rules_quality::crap::RULE_ID as CRAP_RULE_ID;

#[path = "quality_suite/complexity_rule.rs"]
mod complexity_rule;
#[path = "quality_suite/crap_complexity_ceiling.rs"]
mod crap_complexity_ceiling;
#[path = "quality_suite/crap_options.rs"]
mod crap_options;
#[path = "quality_suite/crap_unknown_coverage.rs"]
mod crap_unknown_coverage;
#[path = "quality_suite/duplication_rule.rs"]
mod duplication_rule;
#[path = "quality_suite/file_complexity.rs"]
mod file_complexity;
