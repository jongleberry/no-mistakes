use serde::Deserialize;
use serde_yaml::Value;
use std::collections::BTreeMap;

mod lines;
mod message;
pub mod policy;
mod scalar;
pub mod scan;

pub const RULE_ID: &str = "github-actions-action-input-policy";

#[derive(Deserialize, Default)]
#[serde(default, deny_unknown_fields)]
pub struct Options {
    pub include: Vec<String>,
    pub actions: Vec<ActionSpec>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ActionSpec {
    pub uses: String,
    #[serde(default)]
    pub require: BTreeMap<String, Value>,
    #[serde(default)]
    pub ban: Vec<String>,
    #[serde(default, rename = "allowedInputs")]
    pub allowed_inputs: Option<Vec<String>>,
    #[serde(default, rename = "requiredPresent")]
    pub required_present: Vec<String>,
}
