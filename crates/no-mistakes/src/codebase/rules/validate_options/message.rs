use crate::config::v2::schema::RuleDef;

/// Ids an entry can name without `check` ever reporting a finding for it.
const WITHOUT_FINDINGS: [&str; 5] = [
    "assert-no-fetch",
    "http-call-static-paths",
    "http-route-static-paths",
    "queue-dashboard-reachability",
    "route-consistency",
];

pub(super) fn unused_message(rule: &RuleDef) -> Option<String> {
    let unused = rule.message.is_some() && WITHOUT_FINDINGS.contains(&rule.rule.as_str());
    unused.then(|| {
        format!(
            "rule `{}` does not support `message`: an entry of this rule reports no findings, so the text would never be shown. Remove `message`",
            rule.rule
        )
    })
}
