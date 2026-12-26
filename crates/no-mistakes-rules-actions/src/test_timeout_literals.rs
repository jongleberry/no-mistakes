use no_mistakes_rule_kernel::config_entries::{entry_indexes, ConfigEntries};
use serde::Deserialize;
use std::collections::BTreeMap;

pub mod scan;
pub use scan::check_source;

pub use no_mistakes_actions_engine::ids::GITHUB_ACTIONS_TEST_TIMEOUT_LITERALS as RULE_ID;

pub const DEFAULT_INCLUDE: &[&str] = &[
    ".github/workflows/**/*.test.mts",
    ".github/workflows/**/*.test.ts",
];

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub struct Options {
    pub include: Vec<String>,
    pub allow: Vec<AllowEntry>,
}

#[derive(Deserialize, Default, Clone)]
#[serde(default, rename_all = "camelCase", deny_unknown_fields)]
pub struct AllowEntry {
    pub file: String,
    pub text: String,
    pub reason: String,
}

pub struct CompiledOptions {
    /// Each `file#text` key with its index in `allow`.
    pub allow: BTreeMap<String, usize>,
    pub config: ConfigEntries,
}

#[must_use]
pub fn compile_allow(allow: &[AllowEntry]) -> CompiledOptions {
    let keys: Vec<_> = allow
        .iter()
        .map(|entry| format!("{}#{}", entry.file.trim(), entry.text.trim()))
        .collect();
    CompiledOptions {
        allow: entry_indexes(&keys),
        config: ConfigEntries::default(),
    }
}

#[cfg(test)]
mod tests;
