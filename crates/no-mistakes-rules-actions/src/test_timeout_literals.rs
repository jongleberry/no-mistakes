use serde::Deserialize;
use std::collections::BTreeSet;

pub mod scan;
pub use scan::check_source;

pub const RULE_ID: &str = "github-actions-test-timeout-literals";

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
    pub allow: BTreeSet<String>,
}

#[must_use]
pub fn compile_allow(allow: &[AllowEntry]) -> CompiledOptions {
    CompiledOptions {
        allow: allow
            .iter()
            .map(|entry| format!("{}#{}", entry.file.trim(), entry.text.trim()))
            .collect(),
    }
}

#[cfg(test)]
mod tests;
