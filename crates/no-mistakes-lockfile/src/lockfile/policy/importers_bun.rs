use super::{
    build_json_importer, normalize_rel_path, npm_alias_target, strip_bom, ImporterMap,
    ImporterParseError, WorkspaceImporterDep,
};
use crate::lockfile::bun::jsonc::parse_document;
use crate::lockfile::js_resolution::split_package_specifier;
use serde_json::{Map, Value};

pub fn parse_bun_importers(content: &str) -> Result<ImporterMap, ImporterParseError> {
    let root = parse_document(strip_bom(content))
        .map_err(|_| ImporterParseError::Malformed("could not be parsed as JSONC".to_owned()))?;
    if !root.is_object() {
        return Err(ImporterParseError::Malformed(
            "Bun lockfile must be a JSON object".to_owned(),
        ));
    }
    let Some(workspaces_value) = root.get("workspaces") else {
        return Err(ImporterParseError::NoImporters(
            "has no `workspaces` importers".to_owned(),
        ));
    };
    let Some(workspaces) = workspaces_value.as_object() else {
        return Err(ImporterParseError::Malformed(
            "`workspaces` must be an object".to_owned(),
        ));
    };
    let packages = match root.get("packages") {
        None => None,
        Some(value) => {
            let map = value.as_object().ok_or_else(|| {
                ImporterParseError::Malformed("`packages` must be an object".to_owned())
            })?;
            for (pkg_key, pkg_val) in map {
                let Some(arr) = pkg_val.as_array() else {
                    return Err(ImporterParseError::Malformed(format!(
                        "package entry `{pkg_key}` must be an array"
                    )));
                };
                if arr
                    .first()
                    .and_then(Value::as_str)
                    .is_none_or(str::is_empty)
                {
                    return Err(ImporterParseError::Malformed(format!(
                        "package entry `{pkg_key}` must start with a non-empty string specifier"
                    )));
                }
            }
            Some(map)
        }
    };
    let mut importers = ImporterMap::new();
    for (ws_key, ws_value) in workspaces {
        let Some(ws_obj) = ws_value.as_object() else {
            return Err(ImporterParseError::Malformed(format!(
                "workspace entry `{ws_key}` must be an object"
            )));
        };
        let path = normalize_rel_path(ws_key);
        let ws_name = ws_obj.get("name").and_then(Value::as_str);
        let importer = build_json_importer(path.clone(), ws_obj, |alias, specifier| {
            resolve_dep(ws_name, packages, alias, specifier)
        })?;
        importers.insert(path, importer);
    }
    if importers.is_empty() {
        return Err(ImporterParseError::NoImporters(
            "has no Bun workspace importers".to_owned(),
        ));
    }
    Ok(importers)
}

fn resolve_dep(
    ws_name: Option<&str>,
    packages: Option<&Map<String, Value>>,
    alias: String,
    specifier: String,
) -> WorkspaceImporterDep {
    let mut resolution_name = None;
    let mut resolved_workspace_path = None;
    if let Some(pkg_spec) = lookup_package_specifier(ws_name, packages, &alias) {
        if let Some((real, reference)) = split_package_specifier(pkg_spec) {
            resolution_name = Some(real.to_owned());
            if let Some(target) = reference.strip_prefix("workspace:") {
                resolved_workspace_path = Some(normalize_rel_path(target));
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

fn lookup_package_specifier<'a>(
    ws_name: Option<&str>,
    packages: Option<&'a Map<String, Value>>,
    alias: &str,
) -> Option<&'a str> {
    let packages = packages?;
    let nested = ws_name
        .filter(|name| !name.is_empty())
        .map(|name| format!("{name}/{alias}"));
    nested
        .as_deref()
        .and_then(|key| packages.get(key))
        .or_else(|| packages.get(alias))
        .and_then(Value::as_array)
        .and_then(|arr| arr.first())
        .and_then(Value::as_str)
}
