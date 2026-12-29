use crate::{
    postgres_no_mutable_sql_registry, postgres_no_unbounded_sql_identifier,
    postgres_sql_cross_file, postgres_sql_statement_policy,
};
use no_mistakes_core::codebase::rules::validate_options::ValidationContext;
use no_mistakes_core::config::v2::{schema::RuleDef, NoMistakesConfig};
use no_mistakes_rule_kernel::validate_options::RuleValidator;

pub(crate) const GRAPH_VALIDATORS: &[RuleValidator<RuleDef, NoMistakesConfig>] = &[
    (
        postgres_no_mutable_sql_registry::RULE_ID,
        cross_file_options,
    ),
    (
        postgres_no_unbounded_sql_identifier::RULE_ID,
        cross_file_options,
    ),
    (postgres_sql_statement_policy::RULE_ID, |rule, _| {
        postgres_sql_statement_policy::compile_options(&rule.strict_rule_options()?).map(drop)
    }),
];

fn cross_file_options(rule: &RuleDef, _context: &ValidationContext<'_>) -> anyhow::Result<()> {
    // Project materialization owns this key and rejects authored copies of it.
    if rule.options.get("sqlIncludeLocked").is_none() {
        no_mistakes_core::codebase::rules::validate_options::validate_low_alias(rule)?;
    }
    postgres_sql_cross_file::compile(&rule.rule, &rule.strict_rule_options()?).map(drop)
}
