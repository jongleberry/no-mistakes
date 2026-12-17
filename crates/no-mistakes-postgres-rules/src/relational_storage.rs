use serde::{Deserialize, Serialize};

mod alias;
mod builtins;
mod compile;
mod findings;
mod scan;
mod text;
mod types;

pub use compile::{compile, Compiled};
pub use scan::{evaluate, Evaluation};

pub const RULE_ID: &str = "postgres-relational-storage";

#[derive(Debug, Clone, Deserialize, Serialize, Default)]
#[serde(default, rename_all = "camelCase", deny_unknown_fields)]
pub struct Options {
    pub schema_catalog_path: String,
    pub allowed_types: Vec<TypeEntry>,
    pub encoded_id_types: Vec<TypeEntry>,
    pub aliases: Vec<ObjectEntry>,
    pub opaque_ids: Vec<ObjectEntry>,
    pub opaque_json: Vec<ObjectEntry>,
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
pub struct ObjectEntry {
    pub object: String,
    pub reason: String,
}

#[cfg(test)]
mod tests;
