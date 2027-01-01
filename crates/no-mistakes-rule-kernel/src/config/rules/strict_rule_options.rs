use super::RuleDef;
use crate::config::option_shapes::plain_expectation;
use crate::validate_options::{ConfigPath, OptionLocation, Segment};
use serde::de::{Deserializer, Visitor};
use serde_yaml::Value;
use std::cell::RefCell;

mod expected_fields;

#[doc(hidden)]
pub fn invalid_option(
    rule: &RuleDef,
    path: ConfigPath,
    detail: impl std::fmt::Display,
) -> anyhow::Error {
    let name = rule
        .name
        .as_deref()
        .map(|name| format!(" application `{name}`"))
        .unwrap_or_default();
    let message = format!(
        "invalid options for rule `{}`{name} at {path}: {detail}",
        rule.rule
    );
    OptionLocation::semantic(path, message)
}

pub(super) fn option_location_from_error<T: serde::de::DeserializeOwned>(
    rule: &RuleDef,
    error: serde_path_to_error::Error<serde_yaml::Error>,
    unknown: Option<String>,
) -> anyhow::Error {
    let mut path = ConfigPath::default().key("options");
    for segment in error.path() {
        path = match segment {
            serde_path_to_error::Segment::Map { key } => path.key(key),
            serde_path_to_error::Segment::Seq { index } => path.index(*index),
            serde_path_to_error::Segment::Enum { variant } => path.key(variant),
            serde_path_to_error::Segment::Unknown => break,
        };
    }
    if let Some(key) = &unknown {
        path = path.key(key);
    }
    let serde_path = error.path().to_string();
    let location = match unknown {
        Some(key) => format!("options.{key}"),
        None if serde_path.is_empty() || serde_path == "." => "options".into(),
        None => format!("options.{serde_path}"),
    };
    let name = rule
        .name
        .as_deref()
        .map(|name| format!(" application `{name}`"))
        .unwrap_or_default();
    let mut detail = plain_expectation(&error.inner().to_string());
    if detail == "missing field `kind`" {
        let mut options = rule.decoder_input();
        let segments = &path.as_slice()[1..];
        let mapping = at_path(&mut options, segments);
        let keys: Vec<_> = mapping
            .as_deref()
            .and_then(Value::as_mapping)
            .into_iter()
            .flat_map(serde_yaml::Mapping::keys)
            .filter_map(Value::as_str)
            .map(str::to_owned)
            .collect();
        if let Some(key) = unknown_tag::<T>(&mut options, segments, &keys) {
            return invalid_option(
                rule,
                path.key(key),
                format!("unknown field `{key}`, missing field `kind`"),
            );
        }
        detail.push_str(&format!(". Supplied keys: {keys:?}"));
    }
    OptionLocation::semantic(
        path,
        format!(
            "invalid options for rule `{}`{name} at {location}: {}",
            rule.rule, detail
        ),
    )
}

// Probe only the closest spelling, allowing two edits for a transposition.
// A legitimate sibling's value can itself be a variant name (e.g. base: file).
fn unknown_tag<'a, T: serde::de::DeserializeOwned>(
    options: &mut Value,
    segments: &[Segment],
    keys: &'a [String],
) -> Option<&'a str> {
    let (distance, key) = keys
        .iter()
        .map(|key| (crate::rule_ids::edit_distance(key, "kind"), key.as_str()))
        .min()?;
    if distance > 2 {
        return None;
    }
    // Keep the supplied field in place so the variant must reject it by name.
    let object = at_path(options, segments)?;
    object["kind"] = Value::String(object[key].as_str()?.to_owned());
    let error = T::deserialize(&*options).err()?;
    error
        .to_string()
        .starts_with(&format!("unknown field `{key}`"))
        .then_some(key)
}

fn at_path<'a>(mut value: &'a mut Value, segments: &[Segment]) -> Option<&'a mut Value> {
    for segment in segments {
        value = match segment {
            Segment::Key(key) => value.get_mut(key.as_str())?,
            Segment::Index(index) => value.get_mut(*index)?,
        };
    }
    Some(value)
}

pub(super) struct WithKnownFields<'a> {
    pub(super) options: Value,
    pub(super) rule: &'a str,
    pub(super) embedded_sql: bool,
    pub(super) unknown: &'a RefCell<Option<String>>,
}

impl<'de> Deserializer<'de> for WithKnownFields<'_> {
    type Error = serde_yaml::Error;

    fn deserialize_struct<V: Visitor<'de>>(
        self,
        name: &'static str,
        fields: &'static [&'static str],
        visitor: V,
    ) -> Result<V::Value, Self::Error> {
        if let Some(options) = self.options.as_mapping() {
            for key in options.keys().filter_map(Value::as_str) {
                let known = fields.contains(&key)
                    || (self.rule.starts_with("postgres-") && inherited_postgres_key(key, options))
                    || (self.embedded_sql
                        && matches!(
                            key,
                            "rawSqlTags"
                                | "sqlIdentifierAssertions"
                                | "executorOptionProperties"
                                | "executorOptions"
                                | "reportUnmatchedExecutorNames"
                        ));
                if !known {
                    *self.unknown.borrow_mut() = Some(key.to_string());
                    return Err(expected_fields::unknown_field(self.rule, key, fields));
                }
            }
        }
        self.options.deserialize_struct(name, fields, visitor)
    }

    fn deserialize_any<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, Self::Error> {
        self.options.deserialize_any(visitor)
    }

    serde::forward_to_deserialize_any! {
        bool i8 i16 i32 i64 u8 u16 u32 u64 f32 f64 char str string bytes byte_buf option
        unit unit_struct newtype_struct seq tuple tuple_struct map enum identifier ignored_any
    }
}

// Shared scope fields can be materialized onto rules whose local option type
// only consumes a subset. The Postgres scope validator owns those fields.
fn inherited_postgres_key(key: &str, options: &serde_yaml::Mapping) -> bool {
    // Only project materialization can set this marker. Catalog-only rules
    // declare the path on their local type and need no inherited exception.
    if key == "schemaCatalogPath" {
        return options.contains_key("sqlIncludeLocked");
    }
    matches!(
        key,
        "importSpecifier"
            | "executorNames"
            | "extraExecutorNames"
            | "excludeExecutorNames"
            | "executorFactoryNames"
            | "executorTypeNames"
            | "trustedSqlTags"
            | "unanalyzableSql"
            | "sqlInclude"
            | "sqlIncludeLocked"
    )
}
