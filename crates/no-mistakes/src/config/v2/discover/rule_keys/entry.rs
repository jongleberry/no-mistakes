use super::{ConfigPath, Result, Validation, Value};
use crate::config::v2::schema::RuleDef;
use serde_yaml::Mapping;

impl Validation<'_> {
    pub(super) fn rule_entry(
        &self,
        entry: &Mapping,
        origin: &ConfigPath,
        index: usize,
    ) -> Result<()> {
        let key = if let Some(value) = entry.get("repository") {
            if entry.contains_key("rule")
                || entry.contains_key("scope")
                || value.as_str().is_none_or(|id| id.trim().is_empty())
            {
                let line = self.line(&origin.clone().key("repository"));
                anyhow::bail!("{}:{line}: rules[{index}] requires a nonempty rule ID in `repository` without `rule` or `scope`", self.path.display());
            }
            "repository"
        } else {
            "rule"
        };
        let id = entry.get(key).and_then(Value::as_str);
        if let Some(id) = id {
            self.rule_id(id, &origin.clone().key(key))?;
        }
        if id == Some("postgres-grouping-not-aggregation") {
            self.validate_advisory_rule(entry, origin, index)?;
        }
        for key in entry.keys() {
            let name = key
                .as_str()
                .map_or_else(|| format!("{key:?}"), str::to_string);
            if name == "repository" || RuleDef::SUPPORTED_KEYS.contains(&name.as_str()) {
                continue;
            }
            let id = id.unwrap_or("?");
            let location = self.line(&origin.clone().key(&name));
            let hint = if name == "<<" {
                " YAML merge keys (`<<`) are not supported on rule entries; \
                 write the shared keys out on each entry instead."
            } else {
                ""
            };
            let supported = RuleDef::SUPPORTED_KEYS
                .iter()
                .copied()
                .filter(|field| {
                    !entry.contains_key("repository") || !matches!(*field, "rule" | "scope")
                })
                .chain(entry.contains_key("repository").then_some("repository"))
                .collect::<Vec<_>>()
                .join(", ");
            anyhow::bail!(
                "{}:{location}: rules[{index}] (rule `{id}`) has unknown key `{name}`. \
                 Supported keys: {}. An unknown key would be silently ignored, \
                 so fix the spelling or remove it.{hint}",
                self.path.display(),
                supported
            );
        }
        Ok(())
    }

    fn validate_advisory_rule(
        &self,
        entry: &Mapping,
        origin: &ConfigPath,
        index: usize,
    ) -> Result<()> {
        if entry
            .get("severity")
            .is_some_and(|value| value.as_str() != Some("advisory"))
        {
            let line = self.line(&origin.clone().key("severity"));
            anyhow::bail!("{}:{line}: rules[{index}] postgres-grouping-not-aggregation is advisory only; omit severity or use severity: advisory", self.path.display());
        }
        if entry
            .get("options")
            .and_then(Value::as_mapping)
            .is_some_and(|options| options.contains_key("fail"))
        {
            let line = self.line(&origin.clone().key("options").key("fail"));
            anyhow::bail!("{}:{line}: rules[{index}] postgres-grouping-not-aggregation option fail is not supported; remove it because this rule cannot fail a run", self.path.display());
        }
        Ok(())
    }
}
