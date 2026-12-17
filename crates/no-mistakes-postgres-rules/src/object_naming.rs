use no_mistakes_postgres_engine::AllowEntry;
use serde::Deserialize;
use std::collections::BTreeMap;

mod compile;
mod compile_tokens;
mod expand;
mod name_flags;
mod pattern;
mod pattern_bounds;
mod pattern_flags;
mod pattern_walk;
mod policy;
mod replacement;
mod scan;
mod scan_name;

pub use compile::{compile, Compiled};
pub use scan::{evaluate, Evaluation};

pub const RULE_ID: &str = "postgres-object-naming";

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub struct Options {
    schema_catalog_path: String,
    patterns: BTreeMap<String, String>,
    check_constraint_backed_indexes: bool,
    table_min_words: Option<i64>,
    abbreviations: Abbreviations,
    plural: PluralOptions,
    denied_tokens: Vec<DeniedToken>,
    spelling: BTreeMap<String, String>,
    double_underscore: Option<DoubleUnderscore>,
    allow: Vec<AllowEntry>,
}

#[derive(Deserialize, Clone)]
#[serde(default, rename_all = "camelCase")]
struct Abbreviations {
    enabled: bool,
    #[serde(default = "default_min_letters")]
    min_letters: i64,
}

fn default_min_letters() -> i64 {
    3
}

impl Default for Abbreviations {
    fn default() -> Self {
        Self {
            enabled: false,
            min_letters: default_min_letters(),
        }
    }
}

#[derive(Deserialize, Clone)]
#[serde(default, rename_all = "camelCase")]
struct PluralOptions {
    enabled: bool,
    #[serde(default = "default_plural_objects")]
    objects: Vec<String>,
    irregular_plurals: BTreeMap<String, String>,
    uncountable: Vec<String>,
    non_plural_tokens: Vec<String>,
    ignore_patterns: Vec<String>,
}

fn default_plural_objects() -> Vec<String> {
    vec!["table".to_string()]
}

impl Default for PluralOptions {
    fn default() -> Self {
        Self {
            enabled: false,
            objects: default_plural_objects(),
            irregular_plurals: BTreeMap::new(),
            uncountable: Vec::new(),
            non_plural_tokens: Vec::new(),
            ignore_patterns: Vec::new(),
        }
    }
}

#[derive(Deserialize, Clone, Default)]
#[serde(default, rename_all = "camelCase")]
struct DeniedToken {
    token: String,
    replacement: String,
}

#[derive(Deserialize, Clone, Default)]
#[serde(default, rename_all = "camelCase", deny_unknown_fields)]
struct DoubleUnderscore {
    allow_pattern: Option<String>,
}

impl Options {
    pub fn schema_catalog_path(&self) -> &str {
        &self.schema_catalog_path
    }

    pub fn plural_enabled(&self) -> bool {
        self.plural.enabled
    }

    pub fn plural_checks_enums(&self) -> bool {
        self.plural.objects.iter().any(|object| object == "enum")
    }

    pub fn plural_ignore_patterns(&self) -> &[String] {
        &self.plural.ignore_patterns
    }

    pub fn allow_entries(&self) -> &[AllowEntry] {
        &self.allow
    }
}

impl Options {
    pub fn can_audit_plural_patterns(
        &self,
        catalog: &no_mistakes_postgres_engine::SchemaCatalog,
    ) -> bool {
        let can_audit_names = catalog.can_audit_relation_names()
            || (!self.plural_checks_enums() && catalog.can_audit_table_names());
        self.plural_enabled() && can_audit_names && catalog.skipped().is_empty()
    }
}

#[cfg(test)]
mod tests;
