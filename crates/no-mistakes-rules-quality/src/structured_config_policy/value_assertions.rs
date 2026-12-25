use super::keys::Selector;
use super::{AssertionKind, MatchMode, ValueAssertion, RULE_ID};
use anyhow::Result;
use no_mistakes_rule_kernel::finding::RuleFinding;
use serde_yaml::Value;

mod kinds;
#[cfg(test)]
mod kinds_tests;
pub(crate) mod selector;
use kinds::kind_violation;
use selector::{any_groups, values_at_selector};

pub(super) fn assert_value(
    rel: &str,
    root: &Value,
    assertion: &ValueAssertion,
) -> Result<Vec<RuleFinding>> {
    let Some(kind) = assertion.kind else {
        return Ok(Vec::new());
    };
    let Some(selector) = assertion.selector() else {
        return Ok(Vec::new());
    };
    if matches!(
        kind,
        AssertionKind::EqualsFile | AssertionKind::AncestorOverrideSubset
    ) {
        return Ok(Vec::new());
    }
    if assertion.match_mode == MatchMode::Any {
        return Ok(assert_any(rel, root, assertion, selector, kind));
    }
    let selected = values_at_selector(root, selector);
    let label = selector.label();
    let mut findings = Vec::new();
    if selected.has_missing {
        findings.push(assertion_finding(
            rel,
            assertion,
            &label,
            format!("{rel}: config value `{label}` required by assertion is missing"),
        ));
    }
    if selected.values.is_empty() {
        return Ok(findings);
    }
    for value in selected.values {
        if let Some(reason) = kind_violation(value, assertion, kind) {
            findings.push(assertion_finding(
                rel,
                assertion,
                &label,
                format!("{rel}: config value `{label}` {reason}"),
            ));
        }
    }
    Ok(findings)
}

fn assert_any(
    rel: &str,
    root: &Value,
    assertion: &ValueAssertion,
    selector: Selector<'_>,
    kind: AssertionKind,
) -> Vec<RuleFinding> {
    let failed = any_groups(root, selector).into_iter().any(|group| {
        !group
            .iter()
            .any(|value| kind_violation(value, assertion, kind).is_none())
    });
    if !failed {
        return Vec::new();
    }
    let label = selector.label();
    vec![assertion_finding(
        rel,
        assertion,
        &label,
        format!("{rel}: config value `{label}` must match at least one array entry"),
    )]
}

fn assertion_finding(
    rel: &str,
    assertion: &ValueAssertion,
    label: &str,
    fallback: String,
) -> RuleFinding {
    RuleFinding {
        causes: Vec::new(),
        uncovered_lines: Vec::new(),
        rule: RULE_ID.to_string(),
        file: rel.to_string(),
        line: 1,
        message: assertion.message.clone().unwrap_or(fallback),
        import: None,
        target: Some(label.to_string()),
    }
}
