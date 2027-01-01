use crate::{
    postgres_bounded_statements, postgres_conflict_ordering, postgres_explicit_columns,
    postgres_generated_column_predicates, postgres_grouping_not_aggregation,
    postgres_idempotent_insert, postgres_indexed_predicates, postgres_json_relation_ids,
    postgres_lock_inventory, postgres_lock_ordering, postgres_lock_written_rows_only,
    postgres_no_duplicate_keyed_lookups, postgres_no_generated_column_writes, postgres_no_offset,
    postgres_no_test_state_mutation, postgres_no_transformed_uuid_predicates,
    postgres_require_query_annotation, postgres_required_predicates, postgres_sql_shape_policy,
};
use no_mistakes_core::config::v2::{schema::RuleDef, NoMistakesConfig};
use no_mistakes_rule_kernel::validate_options::RuleValidator;

pub(crate) const EMBEDDED_VALIDATORS: &[RuleValidator<RuleDef, NoMistakesConfig>] = &[
    (postgres_bounded_statements::RULE_ID, |rule, _| {
        postgres_bounded_statements::compile_options(&rule.strict_rule_options()?).map(drop)
    }),
    (postgres_conflict_ordering::RULE_ID, |rule, _| {
        postgres_conflict_ordering::compile_options(&rule.strict_rule_options()?).map(drop)
    }),
    (postgres_explicit_columns::RULE_ID, |rule, _| {
        postgres_explicit_columns::compile_options(&rule.strict_rule_options()?).map(drop)
    }),
    (postgres_generated_column_predicates::RULE_ID, |rule, _| {
        postgres_generated_column_predicates::compile::compile_options(&rule.strict_rule_options()?)
            .map(drop)
    }),
    (postgres_grouping_not_aggregation::RULE_ID, |rule, _| {
        postgres_grouping_not_aggregation::compile_options(&rule.strict_rule_options()?).map(drop)
    }),
    (postgres_idempotent_insert::RULE_ID, |rule, _| {
        postgres_idempotent_insert::compile_options(&rule.strict_rule_options()?).map(drop)
    }),
    (postgres_indexed_predicates::RULE_ID, |rule, _| {
        postgres_indexed_predicates::compile_options(&rule.strict_rule_options()?).map(drop)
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
    (postgres_no_generated_column_writes::RULE_ID, |rule, _| {
        postgres_no_generated_column_writes::compile_options(&rule.strict_rule_options()?).map(drop)
    }),
    (postgres_no_offset::RULE_ID, |rule, _| {
        postgres_no_offset::compile_options(&rule.strict_rule_options()?).map(drop)
    }),
    (postgres_no_test_state_mutation::RULE_ID, |rule, _| {
        postgres_no_test_state_mutation::CompiledOptions::new(&rule.strict_rule_options()?)
            .map(drop)
    }),
    (
        postgres_no_transformed_uuid_predicates::RULE_ID,
        |rule, _| {
            postgres_no_transformed_uuid_predicates::compile_options(&rule.strict_rule_options()?)
                .map(drop)
        },
    ),
    (postgres_require_query_annotation::RULE_ID, |rule, _| {
        postgres_require_query_annotation::compile_options(&rule.strict_rule_options()?).map(drop)
    }),
    (postgres_required_predicates::RULE_ID, |rule, _| {
        postgres_required_predicates::compile_options(&rule.strict_rule_options()?).map(drop)
    }),
    (postgres_sql_shape_policy::RULE_ID, |rule, _| {
        postgres_sql_shape_policy::compile_options(&rule.strict_rule_options()?).map(drop)
    }),
];
