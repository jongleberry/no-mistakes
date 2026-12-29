use super::super::analysis_policy::{
    legacy_sql_options, validate_inventory_policy, validate_low_alias,
};
use super::postgres_executors;
use super::strict_rule_options::{option_location_from_error, WithKnownFields};
use super::{RuleDef, RuleScope};
use anyhow::Result;
use serde::de::IntoDeserializer;

impl RuleDef {
    /// Deserializes configured options, preserving the historical fallback-to-default
    /// behavior for library callers.
    pub fn rule_options<T: for<'de> serde::Deserialize<'de> + Default>(&self) -> T {
        self.try_rule_options().unwrap_or_default()
    }

    /// Deserializes configured options with an actionable diagnostic.
    ///
    /// Check entrypoints use this fallible variant so a typo never silently
    /// disables a configured rule. The original [`Self::rule_options`] API
    /// intentionally remains infallible for existing programmatic callers.
    pub fn try_rule_options<T: for<'de> serde::Deserialize<'de> + Default>(&self) -> Result<T> {
        self.validate_common_options()?;
        self.decode_rule_options(false)
    }

    #[doc(hidden)]
    pub fn strict_rule_options<T: for<'de> serde::Deserialize<'de> + Default>(&self) -> Result<T> {
        let parsed = self.decode_rule_options(true)?;
        self.validate_common_options()?;
        Ok(parsed)
    }

    fn decode_rule_options<T: for<'de> serde::Deserialize<'de> + Default>(
        &self,
        strict: bool,
    ) -> Result<T> {
        if matches!(&self.options, serde_yaml::Value::Null)
            || matches!(&self.options, serde_yaml::Value::Mapping(options) if options.is_empty())
        {
            return Ok(T::default());
        }
        if !legacy_sql_options(&self.rule) {
            validate_low_alias(self)?;
        }
        let options = self.decoder_input();
        if matches!(&options, serde_yaml::Value::Mapping(options) if options.is_empty()) {
            return Ok(T::default());
        }
        let unknown = std::cell::RefCell::new(None);
        let result = if strict {
            serde_path_to_error::deserialize(WithKnownFields {
                options,
                postgres: self.rule.starts_with("postgres-"),
                embedded_sql: postgres_executors::PREPARED_EMBEDDED_SQL_RULE_IDS
                    .contains(&self.rule.as_str())
                    && self.rule != "postgres-no-duplicate-keyed-lookups",
                unknown: &unknown,
            })
        } else {
            serde_path_to_error::deserialize(options.into_deserializer())
        };
        result.map_err(|error| option_location_from_error::<T>(self, error, unknown.into_inner()))
    }

    pub(super) fn decoder_input(&self) -> serde_yaml::Value {
        let mut options = self.options.clone();
        if let Some(options) = options.as_mapping_mut() {
            options.remove("effort");
            options.remove("unanalyzable");
            if !legacy_sql_options(&self.rule) {
                options.remove("unanalyzableSql");
            }
        }
        options
    }

    fn validate_common_options(&self) -> Result<()> {
        validate_inventory_policy(self)?;
        self.configured_effort()?;
        postgres_executors::validate(self)
    }

    pub fn applies_to_project(&self, project: &str) -> bool {
        self.enabled && self.projects.iter().any(|name| name == project)
    }

    pub fn applies_to_repository(&self) -> bool {
        self.enabled && self.scope == Some(RuleScope::Repository)
    }
}
