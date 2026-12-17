//! TypeScript project CI and local gate coverage evaluation (`tsconfig-gate-coverage`).

pub mod application;
pub mod command_scan;
pub mod no_check;
mod resolve;
pub mod workflow;

use std::collections::{BTreeMap, BTreeSet};

pub const RULE_ID: &str = "tsconfig-gate-coverage";
#[doc(hidden)]
pub type ProjectSourceInputs = BTreeMap<String, BTreeSet<String>>;

pub fn is_tsconfig_path(path: &str) -> bool {
    if path.split('/').any(|component| component == "node_modules") {
        return false;
    }
    let name = path.rsplit('/').next().unwrap_or_default();
    name == "tsconfig.json"
        || name
            .strip_prefix("tsconfig.")
            .is_some_and(|suffix| !suffix.is_empty() && suffix.ends_with(".json"))
}
