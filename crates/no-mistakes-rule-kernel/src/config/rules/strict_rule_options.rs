use super::RuleDef;
use crate::config::option_shapes::plain_expectation;
use crate::validate_options::{ConfigPath, OptionLocation, Segment};
use serde::de::{Deserializer, Visitor};
use serde_yaml::Value;
use std::cell::RefCell;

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

pub(super) fn option_location_from_error(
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
    // Serde needs the tag before it can check variant fields. Show the keys
    // at that exact mapping without guessing which one was meant or printing values.
    if detail == "missing field `kind`" {
        let mut value = &rule.options;
        for segment in path.as_slice().iter().skip(1) {
            value = match segment {
                Segment::Key(key) => &value[key.as_str()],
                Segment::Index(index) => &value[*index],
            };
        }
        let keys: Vec<_> = value
            .as_mapping()
            .into_iter()
            .flat_map(serde_yaml::Mapping::keys)
            .filter_map(Value::as_str)
            .collect();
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

pub(super) struct WithKnownFields<'a> {
    pub(super) options: Value,
    pub(super) postgres: bool,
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
                    || (self.postgres && inherited_postgres_key(key, options))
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
                    return Err(serde::de::Error::unknown_field(key, fields));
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
