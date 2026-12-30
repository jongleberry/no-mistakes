use super::TestPlan;
use crate::cli::compact_json::expand_warning_template;
use serde_json::{Result, Value};

impl TestPlan {
    pub fn from_saved_json(raw: &str) -> Result<Self> {
        // Preserve line and column diagnostics for ordinary plans.
        serde_json::from_str(raw).or_else(|error| {
            let value: Value = serde_json::from_str(raw)?;
            if is_compact(&value) {
                Self::from_saved_value(value)
            } else {
                Err(error)
            }
        })
    }

    pub fn from_saved_value(mut value: Value) -> Result<Self> {
        if is_compact(&value) {
            if let Some(messages) = value.get_mut("messages").map(Value::take) {
                for row in value
                    .get_mut("warnings")
                    .and_then(Value::as_array_mut)
                    .into_iter()
                    .flatten()
                {
                    if row.get("message").is_some() {
                        continue;
                    }
                    if let (Some(template), Some(file)) = (
                        row["type"]
                            .as_str()
                            .and_then(|kind| messages.get(kind))
                            .and_then(Value::as_str),
                        row["file"].as_str(),
                    ) {
                        row["message"] =
                            expand_warning_template(template, file, row["line"].as_u64()).into();
                    }
                }
            }
        }
        serde_json::from_value(value)
    }
}

fn is_compact(value: &Value) -> bool {
    // The Node facade converts camelCase plan keys to snake_case.
    value
        .get("compactVersion")
        .or_else(|| value.get("compact_version"))
        .and_then(Value::as_u64)
        == Some(u64::from(crate::cli::COMPACT_JSON_VERSION))
}

impl no_mistakes_impacted_checks::WarningRecord for super::Warning {
    fn warning_type(&self) -> &str {
        &self.r#type
    }

    fn file(&self) -> &str {
        &self.file
    }

    fn line(&self) -> Option<u32> {
        self.line
    }

    fn message(&self) -> &str {
        &self.message
    }
}
