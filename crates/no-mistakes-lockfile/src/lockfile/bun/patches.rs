use super::BunValidationError;
use serde_json::{Map, Value};

pub(super) fn paths(
    root: &Value,
    strict: bool,
) -> Result<Option<&Map<String, Value>>, BunValidationError> {
    let Some(value) = root.get("patchedDependencies") else {
        return Ok(None);
    };
    let paths = value.as_object();
    if strict && paths.is_none_or(|map| map.values().any(|path| !path.is_string())) {
        return Err(BunValidationError::Malformed);
    }
    Ok(paths)
}

// Nested installs use path-like package keys. The tuple's first element
// identifies the resolved package and version that Bun patches.
pub(super) fn include_path(
    fingerprint: &mut String,
    specifier: &str,
    patches: Option<&Map<String, Value>>,
) {
    if let Some(path) = patches
        .and_then(|map| map.get(specifier))
        .and_then(Value::as_str)
    {
        fingerprint.push_str("#patch=");
        fingerprint.push_str(path);
    }
}
