use crate::codebase::ts_source::SourceStore;
use no_mistakes_rule_kernel::source_access::RuleSources;
use no_mistakes_rule_kernel::validate_options::ConfigPath;
use no_mistakes_rules_quality::package_json_nested_workspace_coverage::normalize_entry;

use std::path::Path;

pub(super) fn entries(path: &Path, sources: &SourceStore) -> Vec<String> {
    sources
        .parse_json_path(path)
        .ok()
        .and_then(|value| {
            let workspaces = value.get("workspaces")?;
            // Yarn and Bun also accept `{ "packages": [...] }`.
            let entries = workspaces
                .as_array()
                .or_else(|| workspaces.get("packages")?.as_array())?;
            Some(
                entries
                    .iter()
                    .filter_map(|entry| entry.as_str())
                    .map(normalize_entry)
                    .collect(),
            )
        })
        .unwrap_or_default()
}

pub(super) fn entry_line(path: &Path, entry: &str, sources: &SourceStore) -> usize {
    let index = sources.parse_json_path(path).ok().and_then(|value| {
        value
            .get("workspaces")?
            .as_array()?
            .iter()
            .position(|item| {
                item.as_str()
                    .is_some_and(|item| normalize_entry(item) == entry)
            })
    });
    index
        .and_then(|index| {
            sources.key_line(path, &ConfigPath::default().key("workspaces").index(index))
        })
        .unwrap_or_else(|| line(path, sources))
}

pub(super) fn line(path: &Path, sources: &SourceStore) -> usize {
    super::super::read_language_source(sources, path)
        .and_then(|source| {
            source
                .lines()
                .position(|line| line.contains("\"workspaces\""))
                .map(|index| index + 1)
        })
        .unwrap_or(1)
}

#[cfg(all(test, any(nm_shard_all, nm_shard_1)))]
mod invalid_utf8_tests;
