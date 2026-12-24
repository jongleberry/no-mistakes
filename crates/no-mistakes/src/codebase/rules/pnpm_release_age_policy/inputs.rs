use super::policy::{CooldownEntry, CooldownPolicy};
use super::{ClassifiedFinding, Path, PathBuf, Result, RULE_ID};
use crate::codebase::ts_source::SourceStore;
use serde_json::Value as Json;
use serde_yaml::Value as Yaml;
use std::collections::HashSet;

const DEP_FIELDS: [&str; 4] = [
    "dependencies",
    "devDependencies",
    "optionalDependencies",
    "peerDependencies",
];

pub(super) fn cooldown(
    sources: &SourceStore,
    path: &Path,
) -> Result<Option<Vec<CooldownPolicy>>, String> {
    let yaml = sources.parse_yaml_path(path).map_err(|error| {
        if error.is_io() {
            error.to_string()
        } else {
            format!("failed to parse YAML: {error}")
        }
    })?;
    let mut yaml = yaml.as_ref().clone();
    crate::codebase::structured_value::expand_merge_keys(&mut yaml)
        .map_err(|error| format!("failed to apply YAML merge keys: {error}"))?;
    let Some(updates) = yaml.get("updates").and_then(Yaml::as_sequence) else {
        return Ok(None);
    };
    let policies: Vec<_> = updates
        .iter()
        .enumerate()
        .filter_map(|(update_index, entry)| {
            if entry.get("package-ecosystem").and_then(Yaml::as_str) != Some("npm")
                || !covers_root(entry)
                || entry
                    .get("open-pull-requests-limit")
                    .and_then(Yaml::as_u64)
                    == Some(0)
            {
                return None;
            }
            let entries = cooldown_list(entry, "exclude");
            let include = cooldown_list(entry, "include");
            Some(CooldownPolicy {
                entries,
                include,
                update_index,
            })
        })
        .collect();
    Ok((!policies.is_empty()).then_some(policies))
}

fn cooldown_list(entry: &Yaml, key: &str) -> Vec<CooldownEntry> {
    match entry.get("cooldown").and_then(|c| c.get(key)) {
        Some(Yaml::Sequence(seq)) => seq
            .iter()
            .map(|entry| match entry.as_str() {
                Some(pattern) => CooldownEntry::Pattern(pattern.to_string()),
                None => CooldownEntry::Other,
            })
            .collect(),
        _ => Vec::new(),
    }
}

fn covers_root(entry: &Yaml) -> bool {
    if entry.get("directory").and_then(Yaml::as_str) == Some("/") {
        return true;
    }
    entry
        .get("directories")
        .and_then(Yaml::as_sequence)
        .is_some_and(|directories| {
            directories
                .iter()
                .filter_map(Yaml::as_str)
                .any(directory_covers_root)
        })
}

fn directory_covers_root(directory: &str) -> bool {
    if directory == "/" {
        return true;
    }
    if !directory
        .chars()
        .any(|character| matches!(character, '*' | '?' | '['))
    {
        return false;
    }
    let pattern = directory.strip_prefix('/').unwrap_or(directory);
    no_mistakes_rule_kernel::validate_options::repository_glob(pattern)
        .is_ok_and(|glob| glob.compile_matcher().is_match("."))
}

pub(super) fn active_names(
    root: &Path,
    files: &[PathBuf],
    sources: &SourceStore,
    findings: &mut Vec<ClassifiedFinding>,
) -> HashSet<String> {
    let mut names = HashSet::new();
    for path in files {
        if path.file_name().and_then(|name| name.to_str()) != Some("package.json") {
            continue;
        }
        let json = match sources.parse_json_path(path) {
            Ok(json) => json,
            Err(error) => {
                findings.push(super::super::manifest_analysis::unavailable(
                    root, path, RULE_ID, error,
                ));
                continue;
            }
        };
        for field in DEP_FIELDS {
            let Some(deps) = json.get(field).and_then(Json::as_object) else {
                continue;
            };
            names.extend(deps.keys().cloned());
        }
    }
    names
}

pub(super) fn lockfile_keys(
    sources: &SourceStore,
    path: &Path,
) -> Result<Option<Vec<String>>, String> {
    let source = match sources.read_path(path) {
        Ok(source) => source,
        Err(error) => return Err(format!("pnpm lockfile could not be read: {error}")),
    };
    let docs = crate::codebase::lockfile::pnpm::load_documents(&source)
        .map_err(|error| format!("pnpm lockfile could not be parsed: {error:?}"))?;
    crate::codebase::lockfile::pnpm::validate_env_prefix(&docs).map_err(|_| {
        "pnpm lockfile has a non-env document before the project lockfile".to_string()
    })?;
    Ok(crate::codebase::lockfile::pnpm::package_key_strings(&docs))
}

pub(super) fn bun_lockfile_keys(
    sources: &SourceStore,
    path: &Path,
) -> Result<Vec<String>, String> {
    let source = match sources.read_path(path) {
        Ok(source) => source,
        Err(error) => return Err(format!("bun lockfile could not be read: {error}")),
    };
    let packages = no_mistakes_lockfile::lockfile::bun::parse_checked(&source)
        .map_err(|_| "bun lockfile could not be parsed".to_string())?;
    Ok(packages
        .into_iter()
        .map(|pkg| format!("{}@{}", pkg.name, pkg.version))
        .collect())
}
