use crate::config::v2::{schema::RuleDef, NoMistakesConfig};
use anyhow::Result;
pub(super) use no_mistakes_rules_queues::queue_rate_limit_error_delay::options::*;
use std::collections::BTreeSet;
use std::path::Path;

pub(crate) fn collect_application_errors(
    _root: &Path,
    _config: &NoMistakesConfig,
    rule: &RuleDef,
) -> Result<BTreeSet<String>> {
    let options = rule.strict_rule_options::<Options>()?;
    match validate(&options) {
        Ok(_) => Ok(BTreeSet::new()),
        Err(error) => Ok(BTreeSet::from([format!("{error:#}")])),
    }
}
