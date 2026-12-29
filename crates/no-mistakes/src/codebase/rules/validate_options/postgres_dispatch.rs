use super::{postgres, postgres_compiled, postgres_sql, RuleValidator, ValidationContext};
use crate::config::v2::schema::RuleDef;
use anyhow::Result;
use std::collections::BTreeSet;

pub(super) const POSTGRES_VALIDATORS: &[&[RuleValidator]] = &[
    postgres::VALIDATORS,
    postgres_compiled::VALIDATORS,
    postgres_sql::VALIDATORS,
];

pub(in crate::codebase::rules) fn validate_postgres_rule(
    rule: &RuleDef,
    context: &ValidationContext<'_>,
) -> Option<Result<BTreeSet<String>>> {
    if rule.rule == crate::codebase::rules::POSTGRES_LOCK_REASON {
        return Some(
            crate::codebase::rules::postgres_lock_reason::collect_application_errors(
                context.root,
                context.config,
                rule,
            ),
        );
    }
    let validate = POSTGRES_VALIDATORS
        .iter()
        .flat_map(|group| group.iter())
        .find_map(|(id, validate)| (*id == rule.rule).then_some(*validate))?;
    Some((|| {
        if let Err(error) = validate(rule, context) {
            if !error.is::<no_mistakes_postgres_engine::catalog::MissingCatalogPath>()
                || !crate::codebase::postgres::SCHEMA_CATALOG_RULE_IDS.contains(&rule.rule.as_str())
                || !crate::codebase::postgres::has_migration_scope(context.config, rule)
            {
                return Err(error);
            }
            let mut supplied = rule.clone();
            supplied.options["schemaCatalogPath"] =
                serde_yaml::Value::String("<schema-catalog>".into());
            validate(&supplied, context)?;
        }
        crate::codebase::postgres::validate_embedded_sql_rule_options(rule)?;
        if rule.options.get("reportUnmatchedExecutorNames").is_some() {
            rule.try_rule_options::<crate::codebase::rules::postgres_unmatched_executors::Options>(
            )?;
        }
        Ok(BTreeSet::new())
    })())
}
