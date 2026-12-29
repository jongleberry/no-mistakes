use crate::{
    postgres_array_columns, postgres_catalog_counts, postgres_column_check_constraints,
    postgres_column_naming, postgres_column_requires_trigger, postgres_constraint_validate,
    postgres_duplicate_function_body, postgres_finite_text_columns, postgres_fk_index,
    postgres_identifier_length, postgres_key_column_types, postgres_materialized_view_shape,
    postgres_no_add_column, postgres_object_naming, postgres_polymorphic_target,
    postgres_redundant_index, postgres_relational_storage, postgres_require_fk_on_delete,
    postgres_require_named_constraints, postgres_required_comments,
    postgres_status_with_lifecycle_timestamps, postgres_table_shape, simple_schema_rule,
};
use anyhow::Result;
use no_mistakes_core::codebase::rules::postgres_hooks;
use no_mistakes_core::config::v2::{schema::RuleDef, NoMistakesConfig};
use no_mistakes_rule_kernel::validate_options::{RuleValidator, ValidationContext};
use std::collections::BTreeSet;

fn decode<T: for<'de> serde::Deserialize<'de> + Default>(
    rule: &RuleDef,
    _context: &ValidationContext<'_, NoMistakesConfig>,
) -> Result<()> {
    rule.strict_rule_options::<T>().map(drop)
}

pub(crate) const SCHEMA_VALIDATORS: &[RuleValidator<RuleDef, NoMistakesConfig>] = &[
    (postgres_array_columns::RULE_ID, |rule, _| {
        no_mistakes_postgres_rules::array_columns::compile(
            &rule.strict_rule_options()?,
            rule.message.clone(),
        )
        .map(drop)
    }),
    (postgres_catalog_counts::RULE_ID, |rule, _| {
        postgres_catalog_counts::options::compile_strict(rule).map(drop)
    }),
    (postgres_column_check_constraints::RULE_ID, |rule, _| {
        postgres_column_check_constraints::compile(
            &rule.strict_rule_options()?,
            rule.message.clone(),
        )
        .map(drop)
    }),
    (postgres_column_naming::RULE_ID, |rule, _| {
        postgres_column_naming::validate_options(&rule.strict_rule_options()?, rule.message.clone())
            .map(drop)
    }),
    (postgres_column_requires_trigger::RULE_ID, |rule, _| {
        postgres_column_requires_trigger::compile_options(&rule.strict_rule_options()?).map(drop)
    }),
    (
        postgres_constraint_validate::RULE_ID,
        decode::<simple_schema_rule::Options>,
    ),
    (postgres_duplicate_function_body::RULE_ID, |rule, _| {
        no_mistakes_postgres_rules::duplicate_function_body::compile(
            &rule.strict_rule_options()?,
            rule.message.clone(),
        )
        .map(drop)
    }),
    (postgres_finite_text_columns::RULE_ID, |rule, _| {
        no_mistakes_postgres_rules::finite_text_columns::compile(
            &rule.strict_rule_options()?,
            rule.message.clone(),
        )
        .map(drop)
    }),
    (
        postgres_fk_index::RULE_ID,
        decode::<postgres_fk_index::Options>,
    ),
    (postgres_identifier_length::RULE_ID, |rule, _| {
        postgres_identifier_length::compile_options(&rule.strict_rule_options()?).map(drop)
    }),
    (postgres_key_column_types::RULE_ID, |rule, _| {
        postgres_key_column_types::compile(&rule.strict_rule_options()?, rule.message.clone())
            .map(drop)
    }),
    (postgres_materialized_view_shape::RULE_ID, |rule, _| {
        postgres_materialized_view_shape::compile(&rule.strict_rule_options()?).map(drop)
    }),
    (
        postgres_no_add_column::RULE_ID,
        decode::<postgres_no_add_column::Options>,
    ),
    (postgres_object_naming::RULE_ID, |rule, _| {
        no_mistakes_postgres_rules::object_naming::compile(
            &rule.strict_rule_options()?,
            rule.message.clone(),
        )
        .map(drop)
    }),
    (postgres_polymorphic_target::RULE_ID, |rule, _| {
        postgres_polymorphic_target::compile(&rule.strict_rule_options()?, rule.message.clone())
            .map(drop)
    }),
    (postgres_redundant_index::RULE_ID, |rule, _| {
        rule.strict_rule_options::<postgres_redundant_index::Options>()?
            .validate()
    }),
    (postgres_relational_storage::RULE_ID, |rule, _| {
        postgres_relational_storage::compile(&rule.strict_rule_options()?, rule.message.clone())
            .map(drop)
    }),
    (
        postgres_require_fk_on_delete::RULE_ID,
        decode::<simple_schema_rule::Options>,
    ),
    (
        postgres_require_named_constraints::RULE_ID,
        decode::<simple_schema_rule::Options>,
    ),
    (postgres_required_comments::RULE_ID, |rule, _| {
        postgres_required_comments::compile_options(&rule.strict_rule_options()?).map(drop)
    }),
    (
        postgres_status_with_lifecycle_timestamps::RULE_ID,
        |rule, _| {
            postgres_status_with_lifecycle_timestamps::compile_options(
                &rule.strict_rule_options()?,
                rule.message.clone(),
            )
            .map(drop)
        },
    ),
    (postgres_table_shape::RULE_ID, |rule, _| {
        postgres_table_shape::compile_options(&rule.strict_rule_options()?, rule.message.clone())
            .map(drop)
    }),
];

pub(crate) fn validate(
    rule: &RuleDef,
    context: &ValidationContext<'_, NoMistakesConfig>,
) -> Option<Result<BTreeSet<String>>> {
    if rule.rule == crate::postgres_lock_reason::RULE_ID {
        return Some(crate::postgres_lock_reason::collect_application_errors(
            context.root,
            context.config,
            rule,
        ));
    }
    let validator = SCHEMA_VALIDATORS
        .iter()
        .chain(crate::validate_embedded::EMBEDDED_VALIDATORS.iter())
        .chain(crate::validate_graph::GRAPH_VALIDATORS.iter())
        .find_map(|(id, validate)| (*id == rule.rule).then_some(*validate));
    if let Some(validate) = validator {
        return Some((|| {
            if let Err(error) = validate(rule, context) {
                if !error.is::<no_mistakes_postgres_engine::catalog::MissingCatalogPath>()
                    || !no_mistakes_core::codebase::postgres::SCHEMA_CATALOG_RULE_IDS
                        .contains(&rule.rule.as_str())
                    || !no_mistakes_core::codebase::postgres::has_migration_scope(
                        context.config,
                        rule,
                    )
                {
                    return Err(error);
                }
                let mut supplied = rule.clone();
                supplied.options["schemaCatalogPath"] =
                    serde_yaml::Value::String("<schema-catalog>".into());
                validate(&supplied, context)?;
            }
            no_mistakes_core::codebase::postgres::validate_embedded_sql_rule_options(rule)?;
            if rule.options.get("reportUnmatchedExecutorNames").is_some() {
                rule.try_rule_options::<no_mistakes_core::codebase::rules::postgres_unmatched_executors::Options>()?;
            }
            Ok(BTreeSet::new())
        })());
    }
    postgres_hooks::validate(rule, context)
}
