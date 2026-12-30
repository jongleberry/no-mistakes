use super::{combine_license_parts, optional_version, parse_jsonc_body, RawEntry};
use serde_json::{Map, Value};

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
    collect_components(components, "", &mut entries)?;
    Ok(entries)
}

fn collect_components(
    components: &[Value],
    prefix: &str,
    entries: &mut Vec<RawEntry>,
) -> Result<(), (usize, String)> {
    for (index, comp_val) in components.iter().enumerate() {
        let path = if prefix.is_empty() {
            index.to_string()
        } else {
            format!("{prefix}.{index}")
        };
        let Some(comp) = comp_val.as_object() else {
            return Err((
                1,
                format!("could not parse CycloneDX JSON (component {path} must be an object)."),
            ));
        };
        let name = parse_component_name(comp, &path)?;
        let versions = optional_version(comp.get("version"), || {
            format!("could not parse CycloneDX JSON (component {path})")
        })?;
        for raw_license in extract_licenses(&path, comp.get("licenses"))? {
            entries.push(RawEntry {
                name: name.clone(),
                versions: versions.clone(),
                raw_license,
            });
        }
        if let Some(nested_val) = comp.get("components") {
            let Some(nested) = nested_val.as_array() else {
                return Err((
                    1,
                    format!(
                        "could not parse CycloneDX JSON (component {path} `components` must be an array)."
                    ),
                ));
            };
            collect_components(nested, &path, entries)?;
        }
    }
    Ok(())
}

fn parse_component_name(comp: &Map<String, Value>, path: &str) -> Result<String, (usize, String)> {
    let Some(raw_name) = comp
        .get("name")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
    else {
        return Err((
            1,
            format!(
                "could not parse CycloneDX JSON (component {path} is missing a non-empty `name`)."
            ),
        ));
    };
    let group = match comp.get("group") {
        None | Some(Value::Null) => None,
        Some(Value::String(group)) => Some(group.trim()).filter(|g| !g.is_empty()),
        Some(_) => {
            return Err((
                1,
                format!(
                    "could not parse CycloneDX JSON (component {path} has a non-string `group`)."
                ),
            ))
        }
    };
    let name = match group {
        Some(group) if !raw_name.starts_with(&format!("{group}/")) => {
            format!("{group}/{raw_name}")
        }
        _ => raw_name.to_owned(),
    };
    Ok(name)
}

fn extract_licenses(path: &str, value: Option<&Value>) -> Result<Vec<String>, (usize, String)> {
    let Some(value) = value else {
        return Ok(vec![String::new()]);
    };
    let Some(items) = value.as_array() else {
        return Err((
            1,
            format!(
                "could not parse CycloneDX JSON (component {path} `licenses` must be an array)."
            ),
        ));
    };
    if items.is_empty() {
        return Ok(vec![String::new()]);
    }
    let mut parts = Vec::with_capacity(items.len());
    let mut has_unrecognized = false;
    for item in items {
        let Some(obj) = item.as_object() else {
            return Err((
                1,
                format!("could not parse CycloneDX JSON (component {path} has non-object license entry)."),
            ));
        };
        let entry = extract_license_entry(obj);
        if entry.is_empty() {
            has_unrecognized = true;
        } else {
            parts.push(entry.to_owned());
        }
    }
    // Fail closed when multiple separate license entries are listed without an expression,
    // and report any blank or unrecognized entry alongside recognized ones.
    Ok(combine_license_parts(parts, " AND ", has_unrecognized))
}

fn extract_license_entry(obj: &Map<String, Value>) -> &str {
    obj.get("expression")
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
        .unwrap_or("")
}
