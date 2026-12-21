use super::{
    classify_non_registry_specifier, normalize_rel_path, strip_bom, NonRegistryResolution,
};
use serde_json::{Map, Value};
use std::collections::BTreeSet;

pub fn check_npm_registry_resolutions<F>(
    content: &str,
    fallback_workspace_globs: &[String],
    build_matcher: impl FnOnce(&[String]) -> F,
) -> Result<Vec<NonRegistryResolution>, String>
where
    F: Fn(&str) -> bool,
{
    let root: Value = serde_json::from_str(strip_bom(content))
        .map_err(|error| format!("could not be parsed: {error}"))?;
    let Some(version) = root.get("lockfileVersion").and_then(Value::as_u64) else {
        return Err("is missing numeric `lockfileVersion`".to_owned());
    };
    match version {
        1 => check_v1(&root),
        2 | 3 => check_v2_v3(&root, fallback_workspace_globs, build_matcher),
        other => Err(format!("uses unsupported lockfileVersion {other}")),
    }
}

fn check_v2_v3<F>(
    root: &Value,
    fallback_workspace_globs: &[String],
    build_matcher: impl FnOnce(&[String]) -> F,
) -> Result<Vec<NonRegistryResolution>, String>
where
    F: Fn(&str) -> bool,
{
    let Some(packages) = root.get("packages").and_then(Value::as_object) else {
        return Err("is missing `packages` object".to_owned());
    };
    let mut linked_targets = BTreeSet::new();
    for (key, value) in packages {
        let Some(obj) = value.as_object() else {
            return Err(format!("has non-object package entry `{key}`"));
        };
        if obj.get("link").and_then(Value::as_bool) == Some(true) {
            if let Some(target) = non_empty_str(obj, "resolved") {
                linked_targets.insert(normalize_rel_path(target));
            }
        }
    }
    let globs =
        extract_workspace_globs(packages).unwrap_or_else(|| fallback_workspace_globs.to_vec());
    let is_workspace_dir = build_matcher(&globs);
    let mut findings = Vec::new();
    for (key, value) in packages {
        if key.is_empty() {
            continue;
        }
        let obj = value.as_object().expect("validated above");
        if obj.get("inBundle").and_then(Value::as_bool) == Some(true) {
            continue;
        }
        if let Some(finding) = classify_v2_entry(key, obj, &linked_targets, &is_workspace_dir)? {
            findings.push(finding);
        }
    }
    Ok(findings)
}

fn non_empty_str<'a>(obj: &'a Map<String, Value>, key: &str) -> Option<&'a str> {
    obj.get(key)
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
}

fn optional_non_empty_str<'a>(
    obj: &'a Map<String, Value>,
    field: &str,
    entry_key: &str,
) -> Result<Option<&'a str>, String> {
    match obj.get(field) {
        None => Ok(None),
        Some(val) => val
            .as_str()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(Some)
            .ok_or_else(|| format!("has invalid `{field}` in package entry `{entry_key}`")),
    }
}

fn classify_v2_entry(
    key: &str,
    obj: &Map<String, Value>,
    linked_targets: &BTreeSet<String>,
    is_workspace_dir: &dyn Fn(&str) -> bool,
) -> Result<Option<NonRegistryResolution>, String> {
    let package = display_package_name(key, obj);
    if obj.get("link").and_then(Value::as_bool) == Some(true) {
        let Some(resolved) = non_empty_str(obj, "resolved") else {
            return Err(format!(
                "has unresolvable link entry `{key}` (missing non-empty string `resolved` target)"
            ));
        };
        let target = normalize_rel_path(resolved);
        return Ok(
            (!is_workspace_dir(&target)).then_some(NonRegistryResolution {
                package,
                reason: "directory",
            }),
        );
    }
    let resolved = optional_non_empty_str(obj, "resolved", key)?;
    let in_node_modules = key.contains("node_modules/");
    if !in_node_modules {
        let norm_key = normalize_rel_path(key);
        if is_workspace_dir(&norm_key) || linked_targets.contains(&norm_key) {
            return Ok(None);
        }
    }
    if let Some(resolved) = resolved {
        return Ok(classify_non_registry_specifier(resolved)
            .map(|reason| NonRegistryResolution { package, reason }));
    }
    let needs_finding = !in_node_modules || non_empty_str(obj, "integrity").is_none();
    Ok(needs_finding.then_some(NonRegistryResolution {
        package,
        reason: "directory",
    }))
}

fn extract_workspace_globs(packages: &Map<String, Value>) -> Option<Vec<String>> {
    let ws = packages.get("")?.get("workspaces")?;
    let list = ws
        .as_array()
        .or_else(|| ws.get("packages").and_then(Value::as_array))?;
    let globs: Vec<String> = list
        .iter()
        .filter_map(Value::as_str)
        .map(normalize_rel_path)
        .collect();
    (!globs.is_empty()).then_some(globs)
}

fn display_package_name(key: &str, obj: &Map<String, Value>) -> String {
    let base = key
        .rsplit_once("node_modules/")
        .map(|(_, after)| after)
        .unwrap_or_else(|| obj.get("name").and_then(Value::as_str).unwrap_or(key));
    match non_empty_str(obj, "version") {
        Some(version) => format!("{base}@{version}"),
        None => base.to_owned(),
    }
}

fn check_v1(root: &Value) -> Result<Vec<NonRegistryResolution>, String> {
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
