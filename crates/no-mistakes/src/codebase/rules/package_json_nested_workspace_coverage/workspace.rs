use crate::codebase::ts_source::SourceStore;
use no_mistakes_rules_quality::package_json_nested_workspace_coverage::normalize_entry;

use std::path::Path;

pub(super) fn entries(path: &Path, sources: &SourceStore) -> Vec<String> {
    sources
        .parse_json_path(path)
        .ok()
        .and_then(|value| {
            value
                .get("workspaces")
                .and_then(|value| value.as_array())
                .map(|entries| {
                    entries
                        .iter()
                        .filter_map(|entry| entry.as_str())
                        .map(normalize_entry)
                        .collect()
                })
        })
        .unwrap_or_default()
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
