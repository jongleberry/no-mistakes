pub(crate) mod actions;
pub(crate) mod dynamodb;
mod lcov;
pub(crate) mod quality;
pub(crate) mod queues;
pub(crate) mod testing;
pub(crate) mod tsconfig_gate;

use no_mistakes_core::codebase::rules::rule_set::RuleSet;

pub(crate) fn rules() -> &'static RuleSet {
    static RULES: RuleSet = RuleSet {
        actions: &actions::RULES,
        dynamodb: &dynamodb::RULES,
        postgres: &no_mistakes_register_postgres::RULES,
        quality: &quality::RULES,
        testing: &testing::RULES,
        web: &no_mistakes_rules_web::RULES,
        queue_no_enqueue_in_transaction: queues::transaction::RULE,
        queue_rate_limit_error_delay: queues::rate_limit::RULE,
        tsconfig_gate_coverage: &tsconfig_gate::RULE,
    };
    &RULES
}
