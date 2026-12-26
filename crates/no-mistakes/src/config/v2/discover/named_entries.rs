use anyhow::Result;
use serde_yaml::Value;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// Reject a repeated rule name in one config document, naming both `file:line`s.
/// Only `rules` is checked, so other named sequences keep their single-file meaning.
pub(super) fn check_rule_names(
    value: &Value,
    path: &Path,
    documents: &[super::ConfigDocument],
) -> Result<()> {
    let Some(rules) = value.as_mapping().and_then(|map| map.get("rules")) else {
        return Ok(());
    };
    let mut only_rules = serde_yaml::Mapping::new();
    only_rules.insert(Value::String("rules".into()), rules.clone());
    NamedEntries::default().check(
        &Value::Mapping(only_rules),
        "",
        path,
        None,
        &|path, key, name, nth| super::named_locations::locate(documents, path, key, name, nth),
    )
}

#[derive(Default)]
pub(super) struct NamedEntries {
    seen: BTreeMap<(String, String), PathBuf>,
    /// First position (among same-named entries) of each named
    /// `github-actions-job-timeouts` row, per file.
    timeouts: BTreeMap<(PathBuf, String), usize>,
}

impl NamedEntries {
    pub(super) fn check(
        &mut self,
        value: &Value,
        key: &str,
        path: &Path,
        existing: Option<&Value>,
        locate: &dyn Fn(&Path, &str, &str, usize) -> String,
    ) -> Result<()> {
        match value {
            Value::Mapping(map) => {
                for (name, value) in map {
                    if let Some(name) = name.as_str() {
                        self.check(
                            value,
                            &format!("{key}/{name}"),
                            path,
                            existing
                                .and_then(Value::as_mapping)
                                .and_then(|map| map.get(name)),
                            locate,
                        )?;
                    }
                }
            }
            Value::Sequence(items) => {
                let offset = existing.and_then(Value::as_sequence).map_or(0, Vec::len);
                for (index, value) in items.iter().enumerate() {
                    if let Some(name) = value
                        .as_mapping()
                        .and_then(|map| map.get("name"))
                        .and_then(Value::as_str)
                    {
                        // Shrink-only comparison matches these rows by name across
                        // revisions, so a repeat in one file is as ambiguous as one
                        // across files. Other rules may repeat a name in one file.
                        let nth = items[..index]
                            .iter()
                            .filter(|item| row_name(item) == Some(name))
                            .count();
                        let timeouts_row = key == "/rules"
                            && value
                                .as_mapping()
                                .and_then(|map| map.get("rule").or_else(|| map.get("repository")))
                                .and_then(Value::as_str)
                                == Some(
                                    crate::codebase::rules::github_actions_job_timeouts::RULE_ID,
                                );
                        let entry = (key.to_string(), name.to_string());
                        if let Some(previous) = self.seen.get(&entry) {
                            let first = (previous == path)
                                .then(|| self.timeouts.get(&(path.to_path_buf(), name.to_string())))
                                .flatten()
                                .filter(|_| timeouts_row);
                            if previous != path || first.is_some() {
                                anyhow::bail!(
                                    "duplicate name `{name}` in {key}: {} and {}; names must be unique, rename one",
                                    locate(previous, key, name, first.copied().unwrap_or(0)),
                                    locate(path, key, name, if first.is_some() { nth } else { 0 })
                                );
                            }
                        } else {
                            self.seen.insert(entry, path.to_path_buf());
                        }
                        if timeouts_row {
                            self.timeouts
                                .entry((path.to_path_buf(), name.to_string()))
                                .or_insert(nth);
                        }
                    }
                    self.check(
                        value,
                        &format!("{key}/{}", index + offset),
                        path,
                        None,
                        locate,
                    )?;
                }
            }
            _ => {}
        }
        Ok(())
    }
}

fn row_name(value: &Value) -> Option<&str> {
    value.as_mapping()?.get("name")?.as_str()
}
