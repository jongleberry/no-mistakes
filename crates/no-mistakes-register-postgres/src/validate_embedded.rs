use crate::{postgres_lock_inventory, postgres_lock_written_rows_only};
use no_mistakes_core::config::v2::{schema::RuleDef, NoMistakesConfig};
use no_mistakes_rule_kernel::validate_options::RuleValidator;

pub(crate) const EMBEDDED_VALIDATORS: &[RuleValidator<RuleDef, NoMistakesConfig>] = &[
    (postgres_lock_inventory::RULE_ID, |rule, _| {
        postgres_lock_inventory::options::CompiledOptions::from_options(rule.strict_rule_options()?)
            .map(drop)
    }),
    (postgres_lock_written_rows_only::RULE_ID, |rule, _| {
        postgres_lock_written_rows_only::compile(&rule.strict_rule_options()?).map(drop)
    }),
];
