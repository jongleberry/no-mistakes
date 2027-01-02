use anyhow::Result;
use serde::Deserialize;
use std::collections::BTreeMap;

mod compile;
mod compile_fk;
mod compiled;
mod follow;
mod foreign;
mod require;
mod reserved;
mod scan;
mod singular;
mod types;
pub(crate) use types::canonical_base_type;

#[cfg(test)]
mod tests;

pub use compile::compile;
pub use compiled::Compiled;
pub use scan::{evaluate, evaluate_table, finish_evaluation, Evaluation, TableEvaluation};

pub const RULE_ID: &str = "postgres-column-naming";

pub fn validate_options(options: &Options, message: Option<String>) -> Result<()> {
    compile::compile(options, message).map(drop)
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase", deny_unknown_fields)]
pub struct Options {
    pub schema_catalog_path: String,
    pub type_rules: Vec<TypeRule>,
    pub name_type_rules: Vec<NameTypeRule>,
    pub skip_generated_columns: bool,
    pub ignore_table_patterns: Vec<String>,
    pub forbidden_column_names: Vec<ForbiddenName>,
    pub foreign_keys: ForeignKeyOptions,
    pub allow: Vec<ColumnAllowEntry>,
}

#[derive(Deserialize, Default, Clone)]
#[serde(default, rename_all = "camelCase", deny_unknown_fields)]
pub struct ColumnAllowEntry {
    pub object: String,
    pub reason: String,
}

#[derive(Deserialize, Default, Clone)]
#[serde(default, rename_all = "camelCase", deny_unknown_fields)]
pub struct TypeRule {
    pub types: Vec<String>,
    pub name_pattern: String,
    pub hint: Option<String>,
}

#[derive(Deserialize, Default, Clone)]
#[serde(default, rename_all = "camelCase", deny_unknown_fields)]
pub struct NameTypeRule {
    pub name_pattern: String,
    pub types: Option<Vec<String>>,
    pub forbidden_types: Option<Vec<String>>,
    pub hint: Option<String>,
}

#[derive(Deserialize, Default, Clone)]
#[serde(default, rename_all = "camelCase", deny_unknown_fields)]
pub struct ForbiddenName {
    pub pattern: String,
    pub hint: String,
}

#[derive(Deserialize, Clone)]
#[serde(default, rename_all = "camelCase", deny_unknown_fields)]
pub struct ForeignKeyOptions {
    pub target_suffixes: Vec<TargetSuffix>,
    pub reserved_suffixes: Vec<ReservedSuffix>,
    #[serde(default = "default_target_match")]
    pub target_match: String,
    pub target_names: Vec<TargetName>,
    pub check_self_references: bool,
    pub allow_referenced_column_name: bool,
    pub singular: BTreeMap<String, String>,
    pub follow_composite_foreign_keys: bool,
    pub require_foreign_key: Option<RequireForeignKey>,
}

impl Default for ForeignKeyOptions {
    fn default() -> Self {
        Self {
            target_suffixes: Vec::new(),
            reserved_suffixes: Vec::new(),
            target_match: default_target_match(),
            target_names: Vec::new(),
            check_self_references: false,
            allow_referenced_column_name: false,
            singular: BTreeMap::new(),
            follow_composite_foreign_keys: false,
            require_foreign_key: None,
        }
    }
}

fn default_target_match() -> String {
    "off".to_string()
}

#[derive(Deserialize, Default, Clone)]
#[serde(default, rename_all = "camelCase", deny_unknown_fields)]
pub struct TargetSuffix {
    pub tables: Vec<String>,
    pub suffixes: Vec<String>,
}

#[derive(Deserialize, Default, Clone)]
#[serde(default, rename_all = "camelCase", deny_unknown_fields)]
pub struct ReservedSuffix {
    pub suffix: String,
    pub types: Vec<String>,
    pub tables: Vec<String>,
    pub hint: Option<String>,
}

#[derive(Deserialize, Default, Clone)]
#[serde(default, rename_all = "camelCase", deny_unknown_fields)]
pub struct TargetName {
    pub table_pattern: String,
    pub name: String,
}

#[derive(Deserialize, Default, Clone)]
#[serde(default, rename_all = "camelCase", deny_unknown_fields)]
pub struct RequireForeignKey {
    pub types: Vec<String>,
    pub name_pattern: String,
    pub exempt: Vec<ExemptPattern>,
}

#[derive(Deserialize, Default, Clone)]
#[serde(default, rename_all = "camelCase", deny_unknown_fields)]
pub struct ExemptPattern {
    pub name_pattern: String,
    pub reason: String,
}
