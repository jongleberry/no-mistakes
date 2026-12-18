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
pub(super) struct NamedEntries(BTreeMap<(String, String), PathBuf>);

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
                        let entry = (key.to_string(), name.to_string());
                        if let Some(previous) = self.0.get(&entry) {
                            // Rule rows are matched by name across revisions, so a
                            // repeat in one file is as ambiguous as one across files.
                            let same_file = previous == path;
                            if !same_file || key == "/rules" {
                                let nth = usize::from(same_file);
                                anyhow::bail!(
                                    "duplicate name `{name}` in {key}: {} and {}; names must be unique, rename one",
                                    locate(previous, key, name, 0),
                                    locate(path, key, name, nth)
                                );
                            }
                        } else {
                            self.0.insert(entry, path.to_path_buf());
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
