use no_mistakes_postgres_engine::AllowEntry;
use serde::Deserialize;

mod compile;
mod scan;
mod text;
mod unresolved;

pub use compile::{compile, Compiled};
pub use scan::evaluate;
pub use unresolved::first_unknown_array_type;

pub const RULE_ID: &str = "postgres-array-columns";

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub struct Options {
    pub schema_catalog_path: String,
    #[serde(default = "default_never_allow")]
    pub never_allow_element_types: Vec<String>,
    pub allow_element_types: Vec<String>,
    pub allow_enum_elements: bool,
    pub allow: Vec<AllowEntry>,
}

fn default_never_allow() -> Vec<String> {
    vec!["uuid".to_string()]
}

#[cfg(test)]
mod tests;
