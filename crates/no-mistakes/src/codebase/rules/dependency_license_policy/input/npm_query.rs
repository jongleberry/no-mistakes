use super::{combine_license_parts, parse_jsonc_body, RawEntry};
use serde_json::Value;

pub(super) fn parse(source: &str, rel: &str) -> Result<Vec<RawEntry>, (usize, String)> {
    let value = parse_jsonc_body(source, "could not parse npm query JSON").map_err(|(line, msg)| {
        (
            line,
            format!("{msg}; lockfiles do not contain license metadata — generate with `npm query ':not(:root)' > {rel}`."),
        )
    })?;
    let Some(items) = value.as_array() else {
        return Err((
            1,
            format!(
                "could not parse npm query JSON (expected a JSON array); lockfiles do not contain license metadata — generate with `npm query ':not(:root)' > {rel}`."
            ),
        ));
    };
    let mut entries = Vec::with_capacity(items.len());
    for (index, item) in items.iter().enumerate() {
        let Some(obj) = item.as_object() else {
            return Err((
                1,
                format!("could not parse npm query JSON (entry {index} must be an object)."),
            ));
        };
        let Some(name) = obj
            .get("name")
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|name| !name.is_empty())
        else {
            return Err((
                1,
                format!("could not parse npm query JSON (entry {index} is missing a non-empty `name`)."),
            ));
        };
        let versions = obj
            .get("version")
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|v| !v.is_empty())
            .map(|v| vec![v.to_owned()])
            .unwrap_or_default();
        for raw_license in extract_licenses(obj) {
            entries.push(RawEntry {
                name: name.to_owned(),
                versions: versions.clone(),
                raw_license,
            });
        }
    }
    Ok(entries)
}

fn extract_licenses(obj: &serde_json::Map<String, Value>) -> Vec<String> {
    if let Some(license) = obj.get("license") {
        let extracted = license_value(license);
        if !extracted.is_empty() {
            return vec![extracted];
        }
    }
    if let Some(licenses) = obj.get("licenses").and_then(Value::as_array) {
        let mut parts = Vec::with_capacity(licenses.len());
        let mut has_unrecognized = false;
        for item in licenses {
            let extracted = license_value(item);
            if extracted.is_empty() {
                has_unrecognized = true;
            } else {
                parts.push(extracted);
            }
        }
        return combine_license_parts(parts, " OR ", has_unrecognized);
    }
    vec![String::new()]
}

fn license_value(value: &Value) -> String {
    match value {
        Value::String(s) => s.trim().to_owned(),
        Value::Object(map) => map
            .get("type")
            .and_then(Value::as_str)
            .map(|s| s.trim().to_owned())
            .unwrap_or_default(),
        _ => String::new(),
    }
}
