use super::RuleValidator;
use crate::codebase::rules;

pub(super) const VALIDATORS: &[RuleValidator] = &[
    (rules::postgres_held_client::RULE_ID, |rule, _| {
        rules::postgres_held_client::validate_options(rule)
    }),
    (rules::postgres_sql_fragment_escape::RULE_ID, |rule, _| {
        let options: rules::postgres_sql_fragment_escape::Options = rule.strict_rule_options()?;
        options.validate()
    }),
];
