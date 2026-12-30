//! Reject unknown rule IDs and rule-entry keys before serde silently drops them.
use super::super::validation_hooks::configurable_rule_ids;
use crate::source_locations::{ConfigLocations, ConfigPath};
use anyhow::Result;
use no_mistakes_rule_kernel::config::rules::RuleDef;
use no_mistakes_rule_kernel::rule_ids::closest_rule_id;
use serde_yaml::Value;
use std::cell::OnceCell;
use std::path::Path;

pub(super) fn validate(source: &str, path: &Path) -> Result<()> {
    validate_with_ids(source, path, configurable_rule_ids())
}

fn validate_with_ids(
    source: &str,
    path: &Path,
    known_ids: Option<&'static [&'static str]>,
) -> Result<()> {
    // Syntax errors remain the responsibility of the ordinary config parser.
    let Ok(Value::Mapping(top)) = crate::parse_config::<Value>(source, path) else {
        return Ok(());
    };
    let validation = Validation::new(source, path, known_ids);
    let origin = ConfigPath::default();
    validation.rules(top.get("rules"), &origin.clone().key("rules"), true)?;
    validation.rules(
        top.get("repositoryRules"),
        &origin.clone().key("repositoryRules"),
        false,
    )?;
    for group in ["projects", "overrides"] {
        if let Some(entries) = top.get(group) {
            validation.group_rules(entries, &origin.clone().key(group))?;
        }
    }
    Ok(())
}

pub(super) fn validate_fragment(source: &str, path: &Path, section: &str) -> Result<()> {
    validate_fragment_with_ids(source, path, section, configurable_rule_ids())
}

fn validate_fragment_with_ids(
    source: &str,
    path: &Path,
    section: &str,
    known_ids: Option<&'static [&'static str]>,
) -> Result<()> {
    if !matches!(section, "rules" | "projects") {
        return Ok(());
    }
    let Ok(value) = crate::parse_config::<Value>(source, path) else {
        return Ok(());
    };
    let validation = Validation::new(source, path, known_ids);
    let origin = ConfigPath::default();
    if section == "rules" {
        validation.rules(Some(&value), &origin, true)
    } else {
        validation.group_rules(&value, &origin)
    }
}

struct Validation<'a> {
    source: &'a str,
    path: &'a Path,
    known_ids: Option<&'static [&'static str]>,
    locations: OnceCell<Option<ConfigLocations>>,
}

impl<'a> Validation<'a> {
    fn new(source: &'a str, path: &'a Path, known_ids: Option<&'static [&'static str]>) -> Self {
        Self {
            source,
            path,
            known_ids,
            locations: OnceCell::new(),
        }
    }

    fn line(&self, origin: &ConfigPath) -> usize {
        self.locations
            .get_or_init(|| ConfigLocations::parse(self.source, self.path))
            .as_ref()
            .and_then(|locations| locations.line(origin))
            .unwrap_or(1)
    }

    fn rule_id(&self, id: &str, origin: &ConfigPath) -> Result<()> {
        let Some(known_ids) = self.known_ids else {
            return Ok(());
        };
        if id.trim().is_empty() || known_ids.contains(&id) {
            return Ok(());
        }
        let suggestion = closest_rule_id(id, known_ids.iter().copied())
            .map_or_else(String::new, |c| format!(" Did you mean `{c}`?"));
        let id = no_mistakes_rule_kernel::text::escape_control_chars(id);
        anyhow::bail!(
            "{}:{}: unknown rule ID `{id}`.{suggestion}",
            no_mistakes_rule_kernel::paths::normalize_path(self.path).display(),
            self.line(origin)
        );
    }

    fn rules(&self, value: Option<&Value>, origin: &ConfigPath, applications: bool) -> Result<()> {
        match value {
            Some(Value::Sequence(list)) => {
                for (index, value) in list.iter().enumerate() {
                    let origin = origin.clone().index(index);
                    match value {
                        Value::Mapping(entry) if applications => {
                            self.rule_entry(entry, &origin, index)?;
                        }
                        Value::Mapping(entry) => {
                            if let Some((key, id)) =
                                RuleDef::id_field(|key| entry.get(key)?.as_str())
                            {
                                self.rule_id(id, &origin.clone().key(key))?;
                            }
                        }
                        Value::String(id) if !applications => self.rule_id(id, &origin)?,
                        _ => {}
                    }
                }
            }
            Some(Value::Mapping(entries))
                if !applications
                    || RuleDef::id_field(|key| entries.get(key)?.as_str()).is_none() =>
            {
                for id in entries.keys().filter_map(Value::as_str) {
                    self.rule_id(id, &origin.clone().key(id))?;
                }
            }
            _ => {}
        }
        Ok(())
    }

    fn group_rules(&self, value: &Value, origin: &ConfigPath) -> Result<()> {
        match value {
            Value::Mapping(groups) => {
                for (name, group) in groups {
                    if let Some(name) = name.as_str() {
                        self.rules(
                            group.get("rules"),
                            &origin.clone().key(name).key("rules"),
                            false,
                        )?;
                    }
                }
            }
            Value::Sequence(groups) => {
                for (index, group) in groups.iter().enumerate() {
                    self.rules(
                        group.get("rules"),
                        &origin.clone().index(index).key("rules"),
                        false,
                    )?;
                }
            }
            _ => {}
        }
        Ok(())
    }
}

mod entry;

#[cfg(test)]
mod tests;
