use serde::Deserialize;
use std::collections::HashSet;

pub mod scan;
pub mod source_lines;
pub use scan::{check_parsed, check_source};
pub use source_lines::{mapping_key_line, yaml_parse_line};

pub use no_mistakes_actions_engine::ids::GITHUB_ACTIONS_COMPOSITE_STEP_SCHEMA as RULE_ID;

pub const DEFAULT_INCLUDE: &[&str] = &[
    ".github/actions/**/action.yml",
    ".github/actions/**/action.yaml",
];

/// Composite-action step keys documented by GitHub.
///
/// `timeout-minutes` is intentionally absent: GitHub does not support it on
/// composite-action steps.
pub const DEFAULT_ALLOWED_KEYS: &[&str] = &[
    "name",
    "id",
    "if",
    "uses",
    "run",
    "shell",
    "with",
    "env",
    "working-directory",
    "continue-on-error",
];

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub struct Options {
    pub include: Vec<String>,
    pub allowed_keys: Vec<String>,
    pub extra_forbidden_keys: Vec<String>,
}

pub struct CompiledOptions {
    pub allowed_keys: HashSet<String>,
    pub extra_forbidden_keys: HashSet<String>,
}

#[must_use]
pub fn compile_options(opts: Options) -> CompiledOptions {
    let allowed_keys = if opts.allowed_keys.is_empty() {
        DEFAULT_ALLOWED_KEYS
            .iter()
            .map(|key| (*key).to_string())
            .collect()
    } else {
        opts.allowed_keys.into_iter().collect()
    };
    CompiledOptions {
        allowed_keys,
        extra_forbidden_keys: opts.extra_forbidden_keys.into_iter().collect(),
    }
}

#[cfg(test)]
mod tests;
