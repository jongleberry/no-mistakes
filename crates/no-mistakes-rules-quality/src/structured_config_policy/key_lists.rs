use super::{partial, Policy, RULE_ID};
use no_mistakes_rule_kernel::finding::RuleFinding;
use no_mistakes_workflow_topology::structured_value::PartialYaml;
use serde_yaml::Value;

/// Findings for a policy's `requiredKeys` and `bannedKeys`, in both forms. A key
/// that a partial document cannot settle is skipped.
pub(super) fn findings(
    rel: &str,
    value: &Value,
    policy: &Policy,
    partial: Option<&PartialYaml>,
) -> Vec<RuleFinding> {
    let mut findings = Vec::new();
    let mut report = |label: String, state: &str| {
        findings.push(RuleFinding {
            causes: Vec::new(),
            uncovered_lines: Vec::new(),
            rule: RULE_ID.to_string(),
            file: rel.to_string(),
            line: 1,
            message: format!("{rel}: {state}"),
            import: None,
            target: Some(label),
        });
    };
    for key in &policy.required_keys {
        if partial::listed(value, key, partial) == Some(None) {
            report(
                key.clone(),
                &format!("required config key `{key}` is missing"),
            );
        }
    }
    for keys in &policy.required_key_paths {
        if partial::literal(value, keys, partial) == Some(None) {
            let label = format!("{keys:?}");
            report(
                label.clone(),
                &format!("required config key `{label}` is missing"),
            );
        }
    }
    for key in &policy.banned_keys {
        if partial::listed(value, key, partial).flatten().is_some() {
            report(
                key.clone(),
                &format!("banned config key `{key}` is present"),
            );
        }
    }
    for keys in &policy.banned_key_paths {
        if partial::literal(value, keys, partial).flatten().is_some() {
            let label = format!("{keys:?}");
            report(
                label.clone(),
                &format!("banned config key `{label}` is present"),
            );
        }
    }
    findings
}
