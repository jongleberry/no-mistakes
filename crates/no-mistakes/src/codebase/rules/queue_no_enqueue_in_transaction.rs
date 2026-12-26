//! Host side of `queue-no-enqueue-in-transaction`; the installed `RuleSet` evaluates it.

pub const RULE_ID: &str = "queue-no-enqueue-in-transaction";

pub(crate) fn validate_options(rule: &crate::config::v2::schema::RuleDef) -> anyhow::Result<()> {
    (super::rule_set::installed().queue_no_enqueue_in_transaction.validate)(rule).map(drop)
}

#[cfg(all(test, any(nm_shard_all, nm_shard_1)))]
use super::rule_set::registration::queues::transaction_typescript::check;

#[cfg(all(test, any(nm_shard_all, nm_shard_1)))]
#[path = "queue_no_enqueue_in_transaction_tests.rs"]
mod tests;
