//! Keep a per-call SQL excerpt with its location. It must neither split a
//! repeated explanation nor label every occurrence with the first call.
use super::{message_text, rule_location, RuleFinding, SafeText};

fn parts(finding: &RuleFinding) -> (&str, Option<&str>) {
    let text = message_text(finding);
    if finding.rule == "postgres-no-test-state-mutation" {
        if let Some((reason, input)) = text.split_once("; unproven SQL at ") {
            return (reason, Some(input));
        }
    }
    (text, None)
}

pub(super) fn reason(finding: &RuleFinding) -> &str {
    parts(finding).0
}

pub(super) fn location(finding: &RuleFinding) -> String {
    let location = rule_location(finding);
    match parts(finding).1 {
        Some(input) => format!("{location} unproven SQL at {}", SafeText(input)),
        None => location,
    }
}
