//! Configured entrypoint-to-effect barrier policy types.
use serde::Deserialize;

pub use no_mistakes_rule_kernel::effect_policy::Allowance;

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
