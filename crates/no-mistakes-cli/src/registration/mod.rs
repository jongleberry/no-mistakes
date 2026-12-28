pub(crate) mod actions;
pub(crate) mod dynamodb;
pub(crate) mod quality;
pub(crate) mod queues;
pub(crate) mod testing;
pub(crate) mod tsconfig_gate;

use no_mistakes_core::codebase::rules::rule_set::{install, RuleSet};

fn rules() -> &'static RuleSet {
    static RULES: RuleSet = RuleSet {
        actions: &actions::RULES,
        dynamodb: &dynamodb::RULES,
        quality: &quality::RULES,
        testing: &testing::RULES,
        queue_no_enqueue_in_transaction: queues::transaction::RULE,
        queue_rate_limit_error_delay: queues::rate_limit::RULE,
        tsconfig_gate_coverage: &tsconfig_gate::RULE,
    };
    &RULES
}

ctor::declarative::ctor! {
    // SAFETY: Only publish an immutable static. No allocation, I/O or worker startup.
    #[ctor(unsafe)]
    fn install_rules() {
        install(rules());
    }
}
