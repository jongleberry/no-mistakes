//! Configured entrypoint-to-effect barrier policy types.
use serde::Deserialize;

pub use super::query_reached_per_item::Allowance;

pub const RULE_ID: &str = "entrypoint-effect-barrier";

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Barrier {
    pub module: String,
    pub export: String,
}

#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase", deny_unknown_fields)]
pub struct Options {
    pub entrypoints: Vec<String>,
    pub effects: Vec<String>,
    pub barriers: Vec<Barrier>,
    pub allow: Vec<Allowance>,
}

#[cfg(test)]
mod tests;
