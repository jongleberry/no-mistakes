use super::{ConfigAnchor, DisableDirectivePolicy, RuleFinding, UnusedAllowPolicies, RULE_ID};

pub(crate) fn stale_finding(
    anchor: &ConfigAnchor,
    (policies, policy): (&UnusedAllowPolicies, DisableDirectivePolicy),
    rule: &str,
    option: &str,
    selector: String,
    line: usize,
) -> RuleFinding {
    let finding = anchor.emit(
        RULE_ID,
        line,
        format!("stale {rule} {option} entry `{selector}` matched no finding in this invocation; remove the entry so exceptions cannot hide stale rule intent"),
        Some(rule.to_string()),
        Some(selector),
    );
    policies.record(&finding, policy);
    finding
}
