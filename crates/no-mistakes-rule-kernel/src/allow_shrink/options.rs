use anyhow::{Context, Result};
use serde::Deserialize;
use serde_yaml::Value;

#[derive(Deserialize)]
struct Document {
    #[serde(default)]
    rules: Vec<RuleRow>,
}

#[derive(Deserialize)]
struct RuleRow {
    #[serde(default)]
    rule: String,
    #[serde(default = "enabled")]
    enabled: bool,
    #[serde(default)]
    options: Value,
}

fn enabled() -> bool {
    true
}

/// Enabled applications of `rule_id`, in document order.
///
/// A document that parses and has no matching rule returns an empty list.
/// A document that cannot be parsed is an error: the caller must not treat
/// that as an empty allow list.
pub fn enabled_rule_options(document: &str, rule_id: &str) -> Result<Vec<Value>> {
    let parsed: Document = serde_yaml::from_str(document)
        .with_context(|| format!("parse config while comparing allow lists for {rule_id}"))?;
    Ok(parsed
        .rules
        .into_iter()
        .filter(|rule| rule.enabled && rule.rule == rule_id)
        .map(|rule| rule.options)
        .collect())
}
