use super::model::DynamoMetricsInput;
use anyhow::{bail, Context, Result};
use serde_json::Value;
use std::path::Path;

const FORBIDDEN_NORMALIZED_KEYS: &[&str] = &[
    "item",
    "items",
    "rawitem",
    "rawitems",
    "attributes",
    "tenantkey",
    "tenantid",
    "partitionkeyvalue",
    "pkvalue",
    "skvalue",
];

/// Parse sanitized JSON or YAML DynamoDB metrics, rejecting raw items or tenant keys.
pub fn parse_sanitized_metrics(path: &Path, raw: &str) -> Result<DynamoMetricsInput> {
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .map(str::to_ascii_lowercase);
    let value: Value = match ext.as_deref() {
        Some("yaml" | "yml") => serde_yaml::from_str(raw)
            .with_context(|| format!("parse YAML DynamoDB metrics {}", path.display()))?,
        _ => serde_json::from_str(raw)
            .with_context(|| format!("parse JSON DynamoDB metrics {}", path.display()))?,
    };
    validate_sanitized_value(path, &value, "$")?;
    serde_json::from_value(value)
        .with_context(|| format!("decode DynamoDB metrics {}", path.display()))
}

/// Reject raw items, raw attribute maps, or raw tenant keys anywhere in the metrics payload.
pub fn validate_sanitized_value(path: &Path, value: &Value, pointer: &str) -> Result<()> {
    match value {
        Value::Object(map) => {
            for (key, child) in map {
                let normalized: String = key
                    .chars()
                    .filter(|c| c.is_ascii_alphanumeric())
                    .map(|c| c.to_ascii_lowercase())
                    .collect();
                if FORBIDDEN_NORMALIZED_KEYS.contains(&normalized.as_str()) {
                    bail!(
                        "DynamoDB metrics input `{}` contains unsanitized field `{key}` at `{pointer}.{key}`; omit raw items and tenant keys.",
                        path.display()
                    );
                }
                validate_sanitized_value(path, child, &format!("{pointer}.{key}"))?;
            }
        }
        Value::Array(items) => {
            for (idx, child) in items.iter().enumerate() {
                validate_sanitized_value(path, child, &format!("{pointer}[{idx}]"))?;
            }
        }
        _ => {}
    }
    Ok(())
}
