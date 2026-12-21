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
            Err(_) => Err(malformed("could not be parsed as Yarn lockfile")),
        };
    }
    parse_berry(body)
}

fn parse_berry(content: &str) -> Result<ImporterMap, ImporterParseError> {
    let root: serde_yaml::Value =
        serde_yaml::from_str(content).map_err(|e| malformed(format!("invalid YAML: {e}")))?;
    let Some(map) = root.as_mapping() else {
        return Err(malformed("Yarn Berry lockfile must be a YAML mapping"));
    };
    let mut saw_metadata = false;
    let mut index: BTreeMap<String, SelectorTarget> = BTreeMap::new();
    let mut workspace_entries: Vec<(String, &serde_yaml::Mapping)> = Vec::new();
    for (key, value) in map {
        let Some(key_str) = key.as_str().filter(|s| !s.is_empty()) else {
            return Err(malformed("invalid entry key"));
        };
        if key_str == "__metadata" {
            if !value.is_mapping() {
                return Err(malformed("`__metadata` must be a mapping"));
            }
            saw_metadata = true;
            continue;
        }
        let Some(entry) = value.as_mapping() else {
            return Err(malformed(format!("entry `{key_str}` must be a mapping")));
        };
        let resolution = match entry.get("resolution") {
            None => "",
            Some(val) => val.as_str().ok_or_else(|| {
                malformed(format!("entry `{key_str}` has non-string `resolution`"))
            })?,
        };
        let target = resolution_target(resolution);
        for selector in key_str
            .split(", ")
            .map(|s| s.trim().trim_matches('"'))
            .filter(|s| !s.is_empty())
        {
            index.insert(selector.to_owned(), target.clone());
        }
        if let Some(ws_path) = target.1.clone() {
            workspace_entries.push((ws_path, entry));
        }
    }
    if !saw_metadata {
        return Err(malformed("missing `__metadata` entry"));
    }
    if workspace_entries.is_empty() {
        return Err(ImporterParseError::NoImporters(
            "has no Yarn Berry workspace importers".to_owned(),
        ));
    }
    workspace_entries
        .into_iter()
        .map(|(ws_path, entry)| Ok((ws_path.clone(), build_importer(ws_path, entry, &index)?)))
        .collect()
}

fn malformed(msg: impl Into<String>) -> ImporterParseError {
    ImporterParseError::Malformed(msg.into())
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
) -> Result<WorkspaceImporter, ImporterParseError> {
    let optional_names = optional_meta_names(entry)?;
    let mut dependencies = Vec::new();
    let mut optional_dependencies = Vec::new();
    for (alias, specifier) in yaml_string_map(entry, "dependencies")? {
        let dep = resolve_dep(alias, specifier, index);
        if optional_names.contains(&dep.alias) {
            optional_dependencies.push(dep.clone());
        }
        dependencies.push(dep);
    }
    let peers: Vec<_> = yaml_string_map(entry, "peerDependencies")?
        .into_iter()
        .map(|(alias, spec)| resolve_dep(alias, spec, index))
        .collect();
    Ok(WorkspaceImporter {
        path,
        dependencies,
        dev_dependencies: Vec::new(),
        optional_dependencies,
        peer_dependencies: (!peers.is_empty()).then_some(peers),
        merged_manifest_fields: true,
    })
}

fn optional_meta_names(
    entry: &serde_yaml::Mapping,
) -> Result<BTreeSet<String>, ImporterParseError> {
    let Some(val) = entry.get("dependenciesMeta") else {
        return Ok(BTreeSet::new());
    };
    let Some(meta) = val.as_mapping() else {
        return Err(malformed("`dependenciesMeta` must be a mapping"));
    };
    let mut names = BTreeSet::new();
    for (key, value) in meta {
        let raw = key
            .as_str()
            .ok_or_else(|| malformed("`dependenciesMeta` contains a non-string key"))?;
        let meta_map = value
            .as_mapping()
            .ok_or_else(|| malformed(format!("`dependenciesMeta.{raw}` must be a mapping")))?;
        let is_optional = match meta_map.get("optional") {
            None => false,
            Some(flag) => flag.as_bool().ok_or_else(|| {
                malformed(format!(
                    "`dependenciesMeta.{raw}.optional` must be a boolean"
                ))
            })?,
        };
        if is_optional {
            names.insert(
                split_package_specifier(raw)
                    .map_or(raw, |(n, _)| n)
                    .to_owned(),
            );
        }
    }
    Ok(names)
}

fn yaml_string_map(
    entry: &serde_yaml::Mapping,
    field: &str,
) -> Result<Vec<(String, String)>, ImporterParseError> {
    let Some(value) = entry.get(field) else {
        return Ok(Vec::new());
    };
    let Some(map) = value.as_mapping() else {
        return Err(malformed(format!("`{field}` must be a mapping")));
    };
    map.iter()
        .map(|(k, v)| {
            let key = k
                .as_str()
                .ok_or_else(|| malformed(format!("`{field}` contains a non-string key")))?;
            let spec = v
                .as_str()
                .ok_or_else(|| malformed(format!("`{field}.{key}` must be a string")))?;
            Ok((key.to_owned(), spec.to_owned()))
        })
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
    WorkspaceImporterDep {
        resolution_name: hit
            .and_then(|(name, _)| name.clone())
            .or_else(|| npm_alias_target(&specifier)),
        resolved_workspace_path: hit.and_then(|(_, ws)| ws.clone()),
        alias,
        specifier,
    }
}
