use super::registry_npm::optional_non_empty_str;
use super::{classify_non_registry_specifier, NonRegistryResolution};
use crate::lockfile::js_resolution::has_scheme_prefix;
use serde_json::{Map, Value};

pub(super) fn check_v1(root: &Value) -> Result<Vec<NonRegistryResolution>, String> {
    let Some(deps_value) = root.get("dependencies") else {
        return Ok(Vec::new());
    };
    let Some(deps) = deps_value.as_object() else {
        return Err("has non-object `dependencies`".to_owned());
    };
    let mut findings = Vec::new();
    walk_v1_deps(deps, &mut findings)?;
    Ok(findings)
}

fn walk_v1_deps(
    deps: &Map<String, Value>,
    findings: &mut Vec<NonRegistryResolution>,
) -> Result<(), String> {
    for (name, value) in deps {
        let Some(obj) = value.as_object() else {
            return Err(format!("has non-object dependency entry `{name}`"));
        };
        if obj.get("bundled").and_then(Value::as_bool) != Some(true) {
            let version = optional_non_empty_str(obj, "version", name)?.unwrap_or("");
            let resolved = optional_non_empty_str(obj, "resolved", name)?.unwrap_or("");
            if !resolved.is_empty() && !has_scheme_prefix(resolved) {
                return Err(format!(
                    "has unrecognized `resolved` `{resolved}` in dependency entry `{name}`"
                ));
            }
            let reason = classify_non_registry_specifier(version)
                .or_else(|| classify_non_registry_specifier(resolved));
            if let Some(reason) = reason {
                let package = if version.is_empty() {
                    name.clone()
                } else {
                    format!("{name}@{version}")
                };
                findings.push(NonRegistryResolution { package, reason });
            }
        }
        if let Some(nested_value) = obj.get("dependencies") {
            let Some(nested) = nested_value.as_object() else {
                return Err(format!("has non-object nested dependencies under `{name}`"));
            };
            walk_v1_deps(nested, findings)?;
        }
    }
    Ok(())
}
