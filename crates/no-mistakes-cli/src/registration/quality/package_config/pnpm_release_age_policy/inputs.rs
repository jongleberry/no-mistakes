use super::catalogs::Catalogs;
use super::policy::{CooldownEntry, CooldownPolicy};
use super::{ClassifiedFinding, Path, PathBuf, Result, RULE_ID};
use no_mistakes_core::codebase::ci_workflows::WorkflowYamlSource;
use no_mistakes_core::codebase::ts_source::SourceStore;
use no_mistakes_lockfile::lockfile::ResolutionKind;
use no_mistakes_rules_quality::pnpm_release_age_policy::{is_local_spec, lock_key_origin};
use serde_json::Value as Json;
use serde_yaml::Value as Yaml;
use std::collections::HashSet;

const DEP_FIELDS: [&str; 4] = [
    "dependencies",
    "devDependencies",
    "optionalDependencies",
    "peerDependencies",
];

pub(crate) fn cooldown(
    sources: &SourceStore,
    path: &Path,
) -> Result<Option<Vec<CooldownPolicy>>, String> {
    let yaml = sources.parse_workflow_yaml(path).map_err(|error| {
        if error.kind == no_mistakes_core::codebase::ci_workflows::WorkflowDocumentErrorKind::Read {
            error.message
        } else {
            format!("failed to parse YAML: {}", error.message)
        }
    })?;
    let mut yaml = yaml.as_ref().clone();
    no_mistakes_core::codebase::structured_value::expand_merge_keys(&mut yaml)
        .map_err(|error| format!("failed to apply YAML merge keys: {error}"))?;
    let Some(updates) = yaml.get("updates").and_then(Yaml::as_sequence) else {
        return Ok(None);
    };
    let policies: Vec<_> = updates
        .iter()
        .enumerate()
        .filter_map(|(update_index, entry)| {
            if !super::dependabot_entry::is_compared(entry) {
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

/// Where manifests and the lockfile get each name from. A name with one
/// registry source is downloaded, whatever else declares it.
#[derive(Default)]
pub(super) struct Origins {
    local: HashSet<String>,
    registry: HashSet<String>,
}

impl Origins {
    fn record(&mut self, name: &str, local: bool) {
        let names = if local {
            &mut self.local
        } else {
            &mut self.registry
        };
        names.insert(name.to_string());
    }

    pub(super) fn never_downloaded(mut self) -> HashSet<String> {
        self.local.retain(|name| !self.registry.contains(name));
        self.local
    }
}

pub(super) fn active_names(
    root: &Path,
    files: &[PathBuf],
    sources: &SourceStore,
    findings: &mut Vec<ClassifiedFinding>,
    origins: &mut Origins,
    catalogs: &Catalogs,
) -> HashSet<String> {
    let mut names = HashSet::new();
    for path in files {
        if path.file_name().and_then(|name| name.to_str()) != Some("package.json") {
            continue;
        }
        let json = match sources.parse_json_path(path) {
            Ok(json) => json,
            Err(error) => {
                findings.push(
                    no_mistakes_core::codebase::rules::manifest_analysis::unavailable(
                        root, path, RULE_ID, error,
                    ),
                );
                continue;
            }
        };
        for field in DEP_FIELDS {
            let Some(deps) = json.get(field).and_then(Json::as_object) else {
                continue;
            };
            for (name, spec) in deps {
                let local =
                    spec.as_str()
                        .is_some_and(|spec| match spec.strip_prefix("catalog:") {
                            Some(catalog) => catalogs(path, name, catalog)
                                .is_some_and(|held| is_local_spec(&held)),
                            None => is_local_spec(spec),
                        });
                // A peer range asks the consumer for the package: it downloads
                // nothing here, so it says nothing about where the name comes from.
                if local || field != "peerDependencies" {
                    origins.record(name, local);
                }
                names.insert(name.clone());
            }
        }
    }
    names
}

pub(super) fn lockfile_keys(
    sources: &SourceStore,
    path: &Path,
    origins: &mut Origins,
) -> Result<Option<Vec<String>>, String> {
    let source = match sources.read_path(path) {
        Ok(source) => source,
        Err(error) => return Err(format!("pnpm lockfile could not be read: {error}")),
    };
    let docs = no_mistakes_core::codebase::lockfile::pnpm::load_documents(&source)
        .map_err(|error| format!("pnpm lockfile could not be parsed: {error:?}"))?;
    no_mistakes_core::codebase::lockfile::pnpm::validate_env_prefix(&docs).map_err(|_| {
        "pnpm lockfile has a non-env document before the project lockfile".to_string()
    })?;
    let keys = no_mistakes_core::codebase::lockfile::pnpm::package_key_strings(&docs);
    for (name, local) in keys.iter().flatten().filter_map(|key| lock_key_origin(key)) {
        origins.record(name, local);
    }
    Ok(keys)
}

pub(super) fn bun_lockfile_keys(
    sources: &SourceStore,
    path: &Path,
    origins: &mut Origins,
) -> Result<Vec<String>, String> {
    let source = match sources.read_path(path) {
        Ok(source) => source,
        Err(error) => return Err(format!("bun lockfile could not be read: {error}")),
    };
    let packages = no_mistakes_lockfile::lockfile::bun::parse_checked(&source)
        .map_err(|_| "bun lockfile could not be parsed".to_string())?;
    Ok(packages
        .into_iter()
        .map(|pkg| {
            // A workspace entry can carry the member's own version number.
            let local = pkg.kind == ResolutionKind::Workspace || is_local_spec(&pkg.version);
            origins.record(&pkg.name, local);
            format!("{}@{}", pkg.name, pkg.version)
        })
        .collect())
}
