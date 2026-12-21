use super::{
    build_json_importer, normalize_rel_path, npm_alias_target, strip_bom, ImporterMap,
    ImporterParseError, WorkspaceImporterDep,
};
use serde_json::{Map, Value};

pub fn parse_npm_importers(content: &str) -> Result<ImporterMap, ImporterParseError> {
    let root: Value = serde_json::from_str(strip_bom(content))
        .map_err(|error| ImporterParseError::Malformed(format!("invalid JSON: {error}")))?;
    let Some(version) = root.get("lockfileVersion").and_then(Value::as_u64) else {
        return Err(ImporterParseError::Malformed(
            "missing numeric `lockfileVersion`".to_owned(),
        ));
    };
    if version == 1 {
        return Err(ImporterParseError::UnsupportedVersion(
            "uses npm lockfileVersion 1, which does not record workspace importers; regenerate with npm v7+ (lockfileVersion 2 or 3)".to_owned(),
        ));
    }
    if !matches!(version, 2 | 3) {
        return Err(ImporterParseError::UnsupportedVersion(format!(
            "uses unsupported npm lockfileVersion {version}"
        )));
    }
    let Some(packages) = root.get("packages").and_then(Value::as_object) else {
        return Err(ImporterParseError::Malformed(
            "missing `packages` object".to_owned(),
        ));
    };
    let mut importers = ImporterMap::new();
    for (raw_key, value) in packages {
        let Some(obj) = value.as_object() else {
            return Err(ImporterParseError::Malformed(format!(
                "package entry `{raw_key}` must be an object"
            )));
        };
        if obj.get("link").and_then(Value::as_bool) == Some(true) {
            if obj
                .get("resolved")
                .and_then(Value::as_str)
                .is_none_or(|s| s.trim().is_empty())
            {
                return Err(ImporterParseError::Malformed(format!(
                    "link entry `{raw_key}` is missing non-empty string `resolved` target"
                )));
            }
            continue;
        }
        if raw_key.contains("node_modules/") || raw_key.starts_with("../") {
            continue;
        }
        let path = normalize_rel_path(raw_key);
        let importer = build_json_importer(path.clone(), obj, |alias, specifier| {
            resolve_dep(raw_key, packages, alias, specifier)
        })?;
        importers.insert(path, importer);
    }
    if importers.is_empty() {
        return Err(ImporterParseError::NoImporters(
            "has no npm workspace importers".to_owned(),
        ));
    }
    Ok(importers)
}

fn resolve_dep(
    importer_key: &str,
    packages: &Map<String, Value>,
    alias: String,
    specifier: String,
) -> WorkspaceImporterDep {
    let mut resolution_name = None;
    let mut resolved_workspace_path = None;
    if let Some(entry) = lookup_package_entry(importer_key, packages, &alias) {
        if entry.get("link").and_then(Value::as_bool) == Some(true) {
            if let Some(target) = entry.get("resolved").and_then(Value::as_str) {
                resolved_workspace_path = Some(normalize_rel_path(target));
                resolution_name = packages
                    .get(target)
                    .and_then(|t| t.get("name"))
                    .and_then(Value::as_str)
                    .map(ToOwned::to_owned);
            }
        } else if let Some(real_name) = entry.get("name").and_then(Value::as_str) {
            if !real_name.is_empty() {
                resolution_name = Some(real_name.to_owned());
            }
        }
    }
    if resolution_name.is_none() {
        resolution_name = npm_alias_target(&specifier);
    }
    WorkspaceImporterDep {
        alias,
        resolution_name,
        specifier,
        resolved_workspace_path,
    }
}

fn lookup_package_entry<'a>(
    importer_key: &str,
    packages: &'a Map<String, Value>,
    alias: &str,
) -> Option<&'a Map<String, Value>> {
    let mut current = importer_key;
    while !current.is_empty() {
        let candidate = format!("{current}/node_modules/{alias}");
        if let Some(obj) = packages.get(&candidate).and_then(Value::as_object) {
            return Some(obj);
        }
        current = current.rsplit_once('/').map_or("", |(parent, _)| parent);
    }
    let root_candidate = format!("node_modules/{alias}");
    packages.get(&root_candidate).and_then(Value::as_object)
}
