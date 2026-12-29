use crate::{
    postgres_conflict_ordering, postgres_grouping_not_aggregation, postgres_json_relation_ids,
    postgres_lock_inventory, postgres_lock_ordering, postgres_lock_written_rows_only,
    postgres_no_duplicate_keyed_lookups, postgres_no_offset, postgres_no_test_state_mutation,
};
use no_mistakes_core::config::v2::{schema::RuleDef, NoMistakesConfig};
use no_mistakes_rule_kernel::validate_options::RuleValidator;

pub(crate) const EMBEDDED_VALIDATORS: &[RuleValidator<RuleDef, NoMistakesConfig>] = &[
    (postgres_conflict_ordering::RULE_ID, |rule, _| {
        postgres_conflict_ordering::compile_options(&rule.strict_rule_options()?).map(drop)
    }),
    (postgres_grouping_not_aggregation::RULE_ID, |rule, _| {
        postgres_grouping_not_aggregation::compile_options(&rule.strict_rule_options()?).map(drop)
    }),
    (postgres_json_relation_ids::RULE_ID, |rule, _| {
        postgres_json_relation_ids::compile::compile_options(&rule.strict_rule_options()?).map(drop)
    }),
    (postgres_lock_inventory::RULE_ID, |rule, _| {
        postgres_lock_inventory::options::CompiledOptions::from_options(rule.strict_rule_options()?)
            .map(drop)
    }),
    (postgres_lock_ordering::RULE_ID, |rule, _| {
        postgres_lock_ordering::compile_options(&rule.strict_rule_options()?).map(drop)
    }),
    (postgres_lock_written_rows_only::RULE_ID, |rule, _| {
        postgres_lock_written_rows_only::compile(&rule.strict_rule_options()?).map(drop)
    }),
    (postgres_no_duplicate_keyed_lookups::RULE_ID, |rule, _| {
        postgres_no_duplicate_keyed_lookups::compile_options(&rule.strict_rule_options()?).map(drop)
    }),
    (postgres_no_offset::RULE_ID, |rule, _| {
        postgres_no_offset::compile_options(&rule.strict_rule_options()?).map(drop)
    }),
    (postgres_no_test_state_mutation::RULE_ID, |rule, _| {
        postgres_no_test_state_mutation::CompiledOptions::new(&rule.strict_rule_options()?)
            .map(drop)
    }),
];
