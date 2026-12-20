use super::{parse_jsonc_body, RawEntry};
use serde_json::Value;

pub(super) fn parse(source: &str) -> Result<Vec<RawEntry>, (usize, String)> {
    let value = parse_jsonc_body(source, "could not parse CycloneDX JSON").map_err(|(line, msg)| {
        (
            line,
            format!("{msg}; expected a CycloneDX JSON BOM with `bomFormat: \"CycloneDX\"` and `components`."),
        )
    })?;
    let Some(root) = value.as_object() else {
        return Err((
            1,
            "could not parse CycloneDX JSON (expected a JSON object).".to_owned(),
        ));
    };
    if root.get("bomFormat").and_then(Value::as_str) != Some("CycloneDX") {
        return Err((
            1,
            "could not parse CycloneDX JSON (missing or mismatched `bomFormat: \"CycloneDX\"`); lockfiles do not contain license metadata.".to_owned(),
        ));
    }
    let Some(components) = root.get("components").and_then(Value::as_array) else {
        return Err((
            1,
            "could not parse CycloneDX JSON (`components` must be an array).".to_owned(),
        ));
    };
    let mut entries = Vec::with_capacity(components.len());
    for (index, comp_val) in components.iter().enumerate() {
        let Some(comp) = comp_val.as_object() else {
            return Err((
                1,
                format!("could not parse CycloneDX JSON (component {index} must be an object)."),
            ));
        };
        let Some(raw_name) = comp
            .get("name")
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|s| !s.is_empty())
        else {
            return Err((
                1,
                format!("could not parse CycloneDX JSON (component {index} is missing a non-empty `name`)."),
            ));
        };
        let name = match comp
            .get("group")
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|g| !g.is_empty())
        {
            Some(group) if !raw_name.starts_with(&format!("{group}/")) => {
                format!("{group}/{raw_name}")
            }
            _ => raw_name.to_owned(),
        };
        let versions = comp
            .get("version")
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|v| !v.is_empty())
            .map(|v| vec![v.to_owned()])
            .unwrap_or_default();
        let raw_license = extract_licenses(index, comp.get("licenses"))?;
        entries.push(RawEntry {
            name,
            versions,
            raw_license,
        });
    }
    Ok(entries)
}

fn extract_licenses(index: usize, value: Option<&Value>) -> Result<String, (usize, String)> {
    let Some(value) = value else {
        return Ok(String::new());
    };
    let Some(items) = value.as_array() else {
        return Err((
            1,
            format!("could not parse CycloneDX JSON (component {index} `licenses` must be an array)."),
        ));
    };
    if items.is_empty() {
        return Ok(String::new());
    }
    let mut parts = Vec::with_capacity(items.len());
    for item in items {
        let Some(obj) = item.as_object() else {
            return Err((
                1,
                format!("could not parse CycloneDX JSON (component {index} has non-object license entry)."),
            ));
        };
        let entry = obj
            .get("expression")
            .and_then(Value::as_str)
            .or_else(|| {
                obj.get("license")
                    .and_then(Value::as_object)
                    .and_then(|lic| {
                        lic.get("id")
                            .and_then(Value::as_str)
                            .or_else(|| lic.get("name").and_then(Value::as_str))
                    })
            })
            .map(str::trim)
            .unwrap_or("");
        if !entry.is_empty() {
            parts.push(entry.to_owned());
        }
    }
    if parts.is_empty() {
        Ok(String::new())
    } else if parts.len() == 1 {
        Ok(parts.remove(0))
    } else {
        // Fail closed when multiple separate license entries are listed without an expression.
        Ok(parts.join(" AND "))
    }
}
