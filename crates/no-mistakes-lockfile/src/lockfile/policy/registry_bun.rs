use super::{classify_non_registry_specifier, strip_bom, NonRegistryResolution};
use crate::lockfile::bun::jsonc::parse_document;
use crate::lockfile::js_resolution::{is_bare_protocol, split_package_specifier};
use serde_json::Value;

pub fn check_bun_registry_resolutions(content: &str) -> Result<Vec<NonRegistryResolution>, String> {
    let root = parse_document(strip_bom(content))
        .map_err(|_| "could not be parsed as JSONC".to_owned())?;
    if let Some(overrides) = root.get("overrides") {
        if !overrides.is_object() {
            return Err("has non-object `overrides` field".to_owned());
        }
    }
    if let Some(workspaces) = root.get("workspaces") {
        if !workspaces.is_object() {
            return Err("has non-object `workspaces` field".to_owned());
        }
    }
    let Some(packages) = root.get("packages").and_then(Value::as_object) else {
        return Err("is missing `packages` object".to_owned());
    };
    let mut findings = Vec::new();
    for (key, value) in packages {
        let Some(arr) = value.as_array() else {
            return Err(format!("has non-array package entry `{key}`"));
        };
        let Some(specifier) = arr
            .first()
            .and_then(Value::as_str)
            .filter(|s| !s.is_empty())
        else {
            return Err(format!("has invalid package tuple `{key}`"));
        };
        let (package, reason) = if let Some((name, reference)) = split_package_specifier(specifier)
        {
            (name.to_owned(), classify_non_registry_specifier(reference))
        } else if is_bare_protocol(specifier) {
            (key.clone(), classify_non_registry_specifier(specifier))
        } else {
            return Err(format!(
                "has unrecognized package specifier `{specifier}` for `{key}`"
            ));
        };
        if let Some(reason) = reason {
            findings.push(NonRegistryResolution { package, reason });
        }
    }
    Ok(findings)
}
