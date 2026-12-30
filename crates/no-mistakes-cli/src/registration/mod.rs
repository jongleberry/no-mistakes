pub(crate) use no_mistakes_core::codebase::rules::lcov_reports as lcov;
pub(crate) mod quality;

use no_mistakes_core::codebase::rules::rule_set::RuleSet;

pub(crate) fn rules() -> &'static RuleSet {
    static RULES: RuleSet = RuleSet {
        actions: &no_mistakes_register_ops::actions::RULES,
        dynamodb: &no_mistakes_register_ops::dynamodb::RULES,
        postgres: &no_mistakes_register_postgres::RULES,
        graph_policy: &no_mistakes_rules_graph_policy::RULES,
        quality: &quality::RULES,
        testing: &no_mistakes_register_testing::RULES,
        web: &no_mistakes_rules_web::RULES,
        queue_no_enqueue_in_transaction: no_mistakes_register_ops::queues::transaction::RULE,
        queue_rate_limit_error_delay: no_mistakes_register_ops::queues::rate_limit::RULE,
        tsconfig_gate_coverage: &no_mistakes_register_ops::tsconfig_gate::RULE,
    };
    &RULES
}
