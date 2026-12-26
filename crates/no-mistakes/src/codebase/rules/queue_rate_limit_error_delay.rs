//! Host side of `queue-rate-limit-error-delay`; the installed `RuleSet` evaluates it.

use crate::codebase::dependencies::graph::GraphBuildPlan;
use crate::config::v2::{schema::RuleDef, NoMistakesConfig};
use anyhow::Result;
use std::collections::BTreeSet;

pub const RULE_ID: &str = "queue-rate-limit-error-delay";

#[doc(hidden)]
pub fn demands_analysis(config: &NoMistakesConfig) -> bool {
    !config.rule_applications(RULE_ID).is_empty()
}

pub(crate) fn graph_plan(config: &NoMistakesConfig) -> Option<GraphBuildPlan> {
    demands_analysis(config).then(|| GraphBuildPlan {
        calls: true,
        ..GraphBuildPlan::default()
    })
}

pub(crate) fn collect_application_errors(rule: &RuleDef) -> Result<BTreeSet<String>> {
    (super::rule_set::installed().queue_rate_limit_error_delay.validate)(rule)
}

#[cfg(all(test, any(nm_shard_all, nm_shard_1)))]
use super::rule_set::registration::queues::rate_limit::check_with_catalog;

#[cfg(all(test, any(nm_shard_all, nm_shard_1)))]
#[path = "queue_rate_limit_error_delay_tests.rs"]
mod tests;
