use crate::postgres_sql_statement_policy;
use no_mistakes_core::config::v2::{schema::RuleDef, NoMistakesConfig};
use no_mistakes_rule_kernel::validate_options::RuleValidator;

pub(crate) const GRAPH_VALIDATORS: &[RuleValidator<RuleDef, NoMistakesConfig>] =
    &[(postgres_sql_statement_policy::RULE_ID, |rule, _| {
        postgres_sql_statement_policy::compile_options(&rule.strict_rule_options()?).map(drop)
    })];
