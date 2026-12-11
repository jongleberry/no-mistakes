use no_mistakes_postgres_engine::AllowEntry;
use serde::Deserialize;

mod compile;
mod evidence;
mod scan;
mod text;

pub use compile::{compile, Compiled};
pub use evidence::first_unknown_key_type;
pub use scan::evaluate;

pub const RULE_ID: &str = "postgres-key-column-types";

fn default_true() -> bool {
    true
}

#[derive(Deserialize)]
#[serde(default, rename_all = "camelCase", deny_unknown_fields)]
pub struct Options {
    pub schema_catalog_path: String,
    pub allowed_types: Vec<String>,
    pub allow_enum_types: bool,
    #[serde(default = "default_true")]
    pub check_primary_keys: bool,
    #[serde(default = "default_true")]
    pub check_foreign_keys: bool,
    pub allow: Vec<AllowEntry>,
}

impl Default for Options {
    fn default() -> Self {
        Self {
            schema_catalog_path: String::new(),
            allowed_types: Vec::new(),
            allow_enum_types: false,
            check_primary_keys: true,
            check_foreign_keys: true,
            allow: Vec::new(),
        }
    }
}

#[cfg(test)]
mod tests;
