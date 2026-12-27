use anyhow::Result;
use no_mistakes_core::codebase::rules::rule_set::ActionsRule;

mod diagnostics;

use no_mistakes_rules_actions::docker_build_secrets::Options;
pub use no_mistakes_rules_actions::docker_build_secrets::RULE_ID;

pub(crate) fn validate_rule(rule: &no_mistakes_core::config::v2::schema::RuleDef) -> Result<()> {
    let options: Options = rule.strict_rule_options()?;
    no_mistakes_rules_actions::docker_build_secrets::validate_options(&options)
}

pub(super) const RULE: ActionsRule = ActionsRule {
    validate: |rule, _| validate_rule(rule),
    diagnostics: |host, files, defer| {
        diagnostics::run(host.root, host.config, files, host.sources, defer)
    },
};
