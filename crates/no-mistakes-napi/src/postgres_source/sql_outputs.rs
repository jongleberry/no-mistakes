use super::TrustedSqlTag;
use serde::{de::Error, Deserialize, Deserializer};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SqlOutputs {
    #[serde(default)]
    helpers: Vec<TrustedSqlTag>,
}

// Missing means executor-only. An explicit null must not silently disable output facts.
pub(super) fn parse<'de, D: Deserializer<'de>>(
    input: D,
) -> Result<Option<Vec<TrustedSqlTag>>, D::Error> {
    let value = serde_json::Value::deserialize(input)?;
    if !value.is_object() {
        return Err(D::Error::custom(
            "sqlOutputs must be an object with optional helpers",
        ));
    }
    let outputs: SqlOutputs = serde_json::from_value(value)
        .map_err(|error| D::Error::custom(format!("sqlOutputs: {error}")))?;
    if outputs
        .helpers
        .iter()
        .any(|h| h.module.trim().is_empty() || h.name.trim().is_empty())
    {
        return Err(D::Error::custom(
            "sqlOutputs.helpers requires nonempty module and name",
        ));
    }
    Ok(Some(outputs.helpers))
}
