use super::js_resolution::{classify_reference, is_bare_protocol, split_package_specifier};
use super::{ResolutionKind, ResolvedPackage};
use serde_json::Value;
use std::collections::{BTreeMap, HashSet};

pub(in crate::lockfile) mod jsonc;
mod patches;
use jsonc::parse_document;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BunValidationError {
    Malformed,
}

type WorkspaceMap = BTreeMap<String, (String, String)>;

pub fn parse(content: &str) -> Vec<ResolvedPackage> {
    parse_inner(content, false).unwrap_or_default()
}

pub fn parse_checked(content: &str) -> Result<Vec<ResolvedPackage>, BunValidationError> {
    parse_inner(content, true)
}

fn parse_inner(content: &str, strict: bool) -> Result<Vec<ResolvedPackage>, BunValidationError> {
    let root = parse_document(content)?;
    let overrides = root.get("overrides");
    if strict && overrides.is_some_and(|value| !value.is_object()) {
        return Err(BunValidationError::Malformed);
    }
    let workspaces = parse_workspaces(root.get("workspaces"), strict)?;
    let patches = patches::paths(&root, strict)?;
    let Some(packages) = root.get("packages").and_then(Value::as_object) else {
        return if strict {
            Err(BunValidationError::Malformed)
        } else {
            Ok(Vec::new())
        };
    };
    let mut emitted_workspaces = HashSet::new();
    let mut resolved = Vec::new();
    for (name, entry) in packages {
        match parse_entry(
            name,
            entry,
            &workspaces,
            &mut emitted_workspaces,
            patches,
            strict,
        ) {
            Some(pkg) => resolved.push(pkg),
            None if strict => return Err(BunValidationError::Malformed),
            None => {}
        }
    }
    for (path, (name, version)) in workspaces {
        if !emitted_workspaces.contains(&path) {
            resolved.push(ResolvedPackage {
                name,
                version,
                fingerprint: format!("workspace:{path}"),
                kind: ResolutionKind::Workspace,
            });
        }
    }
    Ok(resolved)
}

fn parse_workspaces(
    value: Option<&Value>,
    strict: bool,
) -> Result<WorkspaceMap, BunValidationError> {
    let Some(value) = value else {
        return Ok(WorkspaceMap::new());
    };
    let Some(map) = value.as_object() else {
        return if strict {
            Err(BunValidationError::Malformed)
        } else {
            Ok(WorkspaceMap::new())
        };
    };
    let mut workspaces = WorkspaceMap::new();
    for (path, entry) in map {
        let Some(obj) = entry.as_object() else {
            if strict {
                return Err(BunValidationError::Malformed);
            }
            continue;
        };
        if path.is_empty() {
            continue;
        }
        let name = obj
            .get("name")
            .and_then(Value::as_str)
            .filter(|s| !s.is_empty())
            .unwrap_or(path)
            .to_string();
        let version = obj
            .get("version")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_string();
        workspaces.insert(normalize_ws_path(path).to_string(), (name, version));
    }
    Ok(workspaces)
}

fn normalize_ws_path(path: &str) -> &str {
    path.trim_start_matches("./").trim_end_matches('/')
}

fn parse_entry(
    name: &str,
    entry: &Value,
    workspaces: &WorkspaceMap,
    emitted_workspaces: &mut HashSet<String>,
    patches: Option<&serde_json::Map<String, Value>>,
    strict: bool,
) -> Option<ResolvedPackage> {
    if name.is_empty() {
        return None;
    }
    let arr = entry.as_array()?;
    let specifier = arr.first()?.as_str().filter(|s| !s.is_empty())?;
    let (pkg_name, raw_ref, mut version, kind) =
        if let Some((n, reference)) = split_package_specifier(specifier) {
            (
                n,
                reference,
                reference.to_string(),
                classify_reference(reference, strict)?,
            )
        } else if is_bare_protocol(specifier) {
            let version = specifier
                .rsplit_once('/')
                .and_then(|(_, tail)| tail.rsplit_once('@'))
                .map(|(_, v)| v)
                .unwrap_or("");
            (
                name,
                specifier,
                version.to_string(),
                classify_reference(specifier, strict)?,
            )
        } else {
            (name, "", String::new(), ResolutionKind::Registry)
        };
    if let Some(ws_path) = raw_ref.strip_prefix("workspace:") {
        let key = normalize_ws_path(ws_path);
        if let Some((_, ws_version)) = workspaces.get(key) {
            if !ws_version.is_empty() {
                version = ws_version.clone();
            }
            emitted_workspaces.insert(key.to_string());
        }
    }
    let mut fingerprint = extract_fingerprint(arr);
    if fingerprint.is_empty() && kind != ResolutionKind::Registry {
        fingerprint = raw_ref.to_string();
    }
    patches::include_path(&mut fingerprint, specifier, patches);
    Some(ResolvedPackage {
        name: pkg_name.to_string(),
        version,
        fingerprint,
        kind,
    })
}

fn extract_fingerprint(arr: &[Value]) -> String {
    if let Some(sri) = arr
        .iter()
        .rev()
        .find_map(|v| v.as_str().filter(|s| s.starts_with("sha")))
    {
        return sri.to_string();
    }
    let info = arr
        .iter()
        .rev()
        .find(|v| v.is_object() && (v.get("integrity").is_some() || v.get("resolved").is_some()));
    let integrity = info
        .and_then(|v| v.get("integrity"))
        .and_then(Value::as_str)
        .unwrap_or("");
    let resolved = info
        .and_then(|v| v.get("resolved"))
        .and_then(Value::as_str)
        .unwrap_or("");
    if integrity.is_empty() {
        resolved.to_string()
    } else {
        integrity.to_string()
    }
}

#[cfg(test)]
mod tests;
