use super::policy::{CooldownEntry, NpmCooldown};
use super::Path;
use crate::codebase::structured_value::expand_merge_keys;
use crate::codebase::ts_source::SourceStore;
use no_mistakes_rule_kernel::validate_options::repository_glob;
use serde_yaml::Value as Yaml;

/// The cooldown exclusions of each npm entry that updates the root manifest.
/// Without such an entry, Dependabot has no policy to compare.
pub(super) fn npm_cooldowns(
    sources: &SourceStore,
    path: &Path,
) -> Result<Vec<NpmCooldown>, String> {
    let yaml = sources.parse_yaml_path(path).map_err(|error| {
        if error.is_io() {
            error.to_string()
        } else {
            format!("failed to parse YAML: {error}")
        }
    })?;
    let mut yaml = yaml.as_ref().clone();
    expand_merge_keys(&mut yaml)
        .map_err(|error| format!("could not apply YAML merge keys: {error}"))?;
    let updates = yaml.get("updates").and_then(Yaml::as_sequence);
    Ok(updates
        .into_iter()
        .flatten()
        .enumerate()
        .filter(|(_, entry)| {
            entry.get("package-ecosystem").and_then(Yaml::as_str) == Some("npm")
                && covers_root(entry)
        })
        .map(|(update, entry)| NpmCooldown {
            update,
            exclude: exclusions(entry),
        })
        .collect())
}

fn covers_root(entry: &Yaml) -> bool {
    let directories = entry.get("directories").and_then(Yaml::as_sequence);
    entry.get("directory").and_then(Yaml::as_str) == Some("/")
        || directories
            .into_iter()
            .flatten()
            .filter_map(Yaml::as_str)
            .any(directory_covers_root)
}

/// Dependabot matches a pattern without its leading `/` against each folder,
/// and names the root folder `.`.
fn directory_covers_root(directory: &str) -> bool {
    directory == "/"
        || (directory.contains(['*', '?', '['])
            && repository_glob(directory.trim_start_matches('/'))
                .is_ok_and(|glob| glob.compile_matcher().is_match(".")))
}

fn exclusions(entry: &Yaml) -> Vec<CooldownEntry> {
    let exclude = entry.get("cooldown").and_then(|value| value.get("exclude"));
    exclude
        .and_then(Yaml::as_sequence)
        .into_iter()
        .flatten()
        .map(|entry| match entry.as_str() {
            Some(pattern) => CooldownEntry::Pattern(pattern.to_string()),
            None => CooldownEntry::Other,
        })
        .collect()
}
