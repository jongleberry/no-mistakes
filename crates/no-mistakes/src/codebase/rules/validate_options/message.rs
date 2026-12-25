use super::targets::ASSERT_NO_FETCH;
use crate::config::v2::schema::RuleDef;

/// Ids an entry can name without `check` ever reporting a finding for it.
const WITHOUT_FINDINGS: [&str; 4] = [
    "http-call-static-paths",
    "http-route-static-paths",
    "queue-dashboard-reachability",
    "route-consistency",
];

pub(super) fn unused_message(rule: &RuleDef) -> Option<String> {
    rule.message.as_ref()?;
    let reason = match rule.rule.as_str() {
        // `check` reports this id in `react`, whether or not an entry names it.
        ASSERT_NO_FETCH => {
            "its findings come from `reactTraits.assertNoFetch`, not from this entry"
        }
        id if WITHOUT_FINDINGS.contains(&id) => "an entry of this rule reports no findings",
        _ => return None,
    };
    Some(format!(
        "rule `{}` does not support `message`: {reason}, so the text would never be shown. Remove `message`",
        rule.rule
    ))
}
