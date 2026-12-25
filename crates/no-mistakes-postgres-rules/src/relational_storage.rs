use serde::{Deserialize, Serialize};

mod alias;
mod alias_case;
mod alias_check;
mod alias_coalesce;
mod alias_sql;
mod builtins;
mod compile;
mod findings;
mod identifier;
mod scan;
mod text;
mod types;

pub use compile::{compile, Compiled};
pub use scan::evaluate;
pub(crate) use types::{enum_keys, may_hold_json};

pub const RULE_ID: &str = "postgres-relational-storage";

fn default_true() -> bool {
    true
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(default, rename_all = "camelCase", deny_unknown_fields)]
pub struct Options {
    pub schema_catalog_path: String,
    pub allowed_types: Vec<TypeEntry>,
    pub encoded_id_types: Vec<TypeEntry>,
    pub encoded_id_name_patterns: Vec<PatternEntry>,
    pub aliases: Vec<ObjectEntry>,
    pub opaque_ids: Vec<ObjectEntry>,
    pub opaque_json: Vec<ObjectEntry>,
    #[serde(default = "default_true")]
    pub check_json: bool,
    pub check_shared_primary_keys: bool,
    pub shared_primary_keys: Vec<ObjectEntry>,
    pub check_composite_primary_keys: bool,
    pub check_generated_composite_primary_keys: bool,
    pub composite_primary_keys: Vec<ObjectEntry>,
}

impl Default for Options {
    fn default() -> Self {
        Self {
            schema_catalog_path: String::new(),
            allowed_types: Vec::new(),
            encoded_id_types: Vec::new(),
            encoded_id_name_patterns: Vec::new(),
            aliases: Vec::new(),
            opaque_ids: Vec::new(),
            opaque_json: Vec::new(),
            check_json: true,
            check_shared_primary_keys: false,
            shared_primary_keys: Vec::new(),
            check_composite_primary_keys: false,
            check_generated_composite_primary_keys: false,
            composite_primary_keys: Vec::new(),
        }
    }
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct TypeEntry {
    #[serde(rename = "type")]
    pub type_name: String,
    pub reason: String,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct PatternEntry {
    pub pattern: String,
    pub reason: String,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct ObjectEntry {
    pub object: Option<String>,
    pub pattern: Option<String>,
    pub reason: String,
}

#[cfg(test)]
mod tests;
