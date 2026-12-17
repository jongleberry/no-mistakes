use no_mistakes_postgres_engine::AllowEntry;
use serde::Deserialize;

mod collect;
mod compile;
mod parse;
mod pin;
mod scan;
mod text;

pub use collect::first_unknown_type;
pub use compile::{compile, Compiled};
pub use scan::{evaluate, Evaluation};

pub const RULE_ID: &str = "postgres-finite-text-columns";

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub struct Options {
    schema_catalog_path: String,
    #[serde(default = "default_column_types")]
    column_types: Vec<String>,
    name_patterns: Vec<String>,
    skip_generated_columns: bool,
    ignore_table_patterns: Vec<String>,
    allow: Vec<AllowEntry>,
}

impl Options {
    pub fn schema_catalog_path(&self) -> &str {
        &self.schema_catalog_path
    }

    pub fn ignore_table_patterns(&self) -> &[String] {
        &self.ignore_table_patterns
    }

    pub fn allow_entries(&self) -> &[no_mistakes_postgres_engine::AllowEntry] {
        &self.allow
    }
}

fn default_column_types() -> Vec<String> {
    vec!["text".to_string(), "character varying".to_string()]
}

#[cfg(test)]
mod tests;
