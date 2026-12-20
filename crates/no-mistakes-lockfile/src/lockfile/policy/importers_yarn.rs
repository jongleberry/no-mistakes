use super::{
    normalize_rel_path, npm_alias_target, strip_bom, ImporterMap, ImporterParseError,
    WorkspaceImporter, WorkspaceImporterDep,
};
use crate::lockfile::js_resolution::split_package_specifier;
use crate::lockfile::yarn::parse_checked;
use std::collections::{BTreeMap, BTreeSet};

type SelectorTarget = (Option<String>, Option<String>);

pub fn parse_yarn_importers(content: &str) -> Result<ImporterMap, ImporterParseError> {
    let body = strip_bom(content);
    if !body.contains("__metadata:") {
        return match parse_checked(body) {
            Ok(_) => Err(ImporterParseError::UnsupportedVersion(
                "uses Yarn Classic v1 format, which does not record workspace importers; omit `lockfile` to check package.json manifests directly or upgrade to Yarn Berry".to_owned(),
            )),
            Err(_) => Err(ImporterParseError::Malformed(
                "could not be parsed as Yarn lockfile".to_owned(),
            )),
        };
    }
    parse_berry(body)
}

fn parse_berry(content: &str) -> Result<ImporterMap, ImporterParseError> {
    let root: serde_yaml::Value = serde_yaml::from_str(content)
        .map_err(|error| ImporterParseError::Malformed(format!("invalid YAML: {error}")))?;
    let Some(map) = root.as_mapping() else {
        return Err(ImporterParseError::Malformed(
            "Yarn Berry lockfile must be a YAML mapping".to_owned(),
        ));
    };
    let mut saw_metadata = false;
    let mut index: BTreeMap<String, SelectorTarget> = BTreeMap::new();
    let mut workspace_entries: Vec<(String, &serde_yaml::Mapping)> = Vec::new();
    for (key, value) in map {
        let Some(key_str) = key.as_str().filter(|s| !s.is_empty()) else {
            return Err(ImporterParseError::Malformed(
                "invalid entry key".to_owned(),
            ));
        };
        if key_str == "__metadata" {
            if !value.is_mapping() {
                return Err(ImporterParseError::Malformed(
                    "`__metadata` must be a mapping".to_owned(),
                ));
            }
            saw_metadata = true;
            continue;
        }
        let Some(entry) = value.as_mapping() else {
            return Err(ImporterParseError::Malformed(format!(
                "entry `{key_str}` must be a mapping"
            )));
        };
        let resolution = entry
            .get(serde_yaml::Value::String("resolution".to_owned()))
            .and_then(serde_yaml::Value::as_str)
            .unwrap_or("");
        let target = resolution_target(resolution);
        for selector in key_str.split(", ") {
            let clean = selector.trim().trim_matches('"');
            if !clean.is_empty() {
                index.insert(clean.to_owned(), target.clone());
            }
        }
        if let Some(ws_path) = target.1.clone() {
            workspace_entries.push((ws_path, entry));
        }
    }
    if !saw_metadata {
        return Err(ImporterParseError::Malformed(
            "missing `__metadata` entry".to_owned(),
        ));
    }
    if workspace_entries.is_empty() {
        return Err(ImporterParseError::NoImporters(
            "has no Yarn Berry workspace importers".to_owned(),
        ));
    }
    let mut importers = ImporterMap::new();
    for (ws_path, entry) in workspace_entries {
        importers.insert(ws_path.clone(), build_importer(ws_path, entry, &index));
    }
    Ok(importers)
}

fn resolution_target(resolution: &str) -> SelectorTarget {
    let Some((name, reference)) = split_package_specifier(resolution) else {
        return (None, None);
    };
    let ws_path = reference.strip_prefix("workspace:").map(normalize_rel_path);
    (Some(name.to_owned()), ws_path)
}

fn build_importer(
    path: String,
    entry: &serde_yaml::Mapping,
    index: &BTreeMap<String, SelectorTarget>,
) -> WorkspaceImporter {
    let optional_names = optional_meta_names(entry);
    let mut dependencies = Vec::new();
    let mut optional_dependencies = Vec::new();
    for (alias, specifier) in yaml_string_map(entry, "dependencies") {
        let dep = resolve_dep(alias, specifier, index);
        if optional_names.contains(&dep.alias) {
            optional_dependencies.push(dep.clone());
        }
        dependencies.push(dep);
    }
    let peer_raw = yaml_string_map(entry, "peerDependencies");
    let peer_dependencies = (!peer_raw.is_empty()).then(|| {
        peer_raw
            .into_iter()
            .map(|(alias, specifier)| resolve_dep(alias, specifier, index))
            .collect()
    });
    WorkspaceImporter {
        path,
        dependencies,
        dev_dependencies: Vec::new(),
        optional_dependencies,
        peer_dependencies,
        merged_manifest_fields: true,
    }
}

fn optional_meta_names(entry: &serde_yaml::Mapping) -> BTreeSet<String> {
    let Some(meta) = entry
        .get(serde_yaml::Value::String("dependenciesMeta".to_owned()))
        .and_then(serde_yaml::Value::as_mapping)
    else {
        return BTreeSet::new();
    };
    meta.iter()
        .filter_map(|(key, value)| {
            let is_optional = value
                .get("optional")
                .and_then(serde_yaml::Value::as_bool)
                .unwrap_or(false);
            if !is_optional {
                return None;
            }
            let raw = key.as_str()?;
            Some(
                split_package_specifier(raw)
                    .map_or(raw, |(name, _)| name)
                    .to_owned(),
            )
        })
        .collect()
}

fn yaml_string_map(entry: &serde_yaml::Mapping, field: &str) -> Vec<(String, String)> {
    let Some(map) = entry
        .get(serde_yaml::Value::String(field.to_owned()))
        .and_then(serde_yaml::Value::as_mapping)
    else {
        return Vec::new();
    };
    map.iter()
        .filter_map(|(k, v)| Some((k.as_str()?.to_owned(), v.as_str()?.to_owned())))
        .collect()
}

fn resolve_dep(
    alias: String,
    specifier: String,
    index: &BTreeMap<String, SelectorTarget>,
) -> WorkspaceImporterDep {
    let candidates = [
        format!("{alias}@{specifier}"),
        format!("{alias}@npm:{specifier}"),
        specifier.clone(),
    ];
    let hit = candidates.iter().find_map(|key| index.get(key));
    let resolution_name = hit
        .and_then(|(name, _)| name.clone())
        .or_else(|| npm_alias_target(&specifier));
    let resolved_workspace_path = hit.and_then(|(_, ws_path)| ws_path.clone());
    WorkspaceImporterDep {
        alias,
        resolution_name,
        specifier,
        resolved_workspace_path,
    }
}
