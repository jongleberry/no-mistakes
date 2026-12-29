use super::RuleValidator;
use crate::codebase::rules;

pub(super) const VALIDATORS: &[RuleValidator] = &[
    (rules::postgres_bounded_statements::RULE_ID, |rule, _| {
        rules::postgres_bounded_statements::compile_options(&rule.strict_rule_options()?).map(drop)
    }),
    (rules::postgres_conflict_ordering::RULE_ID, |rule, _| {
        rules::postgres_conflict_ordering::compile_options(&rule.strict_rule_options()?).map(drop)
    }),
    (
        rules::postgres_explain_write_rollback::RULE_ID,
        |rule, _| {
            rules::postgres_explain_write_rollback::validate_options(&rule.strict_rule_options()?)
                .map(drop)
        },
    ),
    (rules::postgres_explicit_columns::RULE_ID, |rule, _| {
        rules::postgres_explicit_columns::compile_options(&rule.strict_rule_options()?).map(drop)
    }),
    (
        rules::postgres_generated_column_predicates::RULE_ID,
        |rule, _| {
            rules::postgres_generated_column_predicates::compile::compile_options(
                &rule.strict_rule_options()?,
            )
            .map(drop)
        },
    ),
    (
        rules::postgres_grouping_not_aggregation::RULE_ID,
        |rule, _| {
            rules::postgres_grouping_not_aggregation::compile_options(&rule.strict_rule_options()?)
                .map(drop)
        },
    ),
    (rules::postgres_idempotent_insert::RULE_ID, |rule, _| {
        rules::postgres_idempotent_insert::compile_options(&rule.strict_rule_options()?).map(drop)
    }),
    (rules::postgres_json_relation_ids::RULE_ID, |rule, _| {
        rules::postgres_json_relation_ids::compile::compile_options(&rule.strict_rule_options()?)
            .map(drop)
    }),
    (rules::postgres_lock_inventory::RULE_ID, |rule, _| {
        rules::postgres_lock_inventory::options::CompiledOptions::from_options(
            rule.strict_rule_options()?,
        )
        .map(drop)
    }),
    (rules::postgres_lock_ordering::RULE_ID, |rule, _| {
        rules::postgres_lock_ordering::compile_options(&rule.strict_rule_options()?).map(drop)
    }),
    (
        rules::postgres_lock_written_rows_only::RULE_ID,
        |rule, _| {
            rules::postgres_lock_written_rows_only::compile(&rule.strict_rule_options()?).map(drop)
        },
    ),
];
