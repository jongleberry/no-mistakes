use anyhow::Result;
use regex::Regex;
use serde::Deserialize;

mod analyze;
pub(crate) mod expressions;
mod hit;
mod line_scan;
mod value_walk;
mod yaml_parse;
mod yaml_text;

pub use line_scan::{
    step_run_lines, step_script_lines, step_uses_lines, ScriptScan, StepRun, StepScript, StepUse,
};

pub use no_mistakes_actions_engine::ids::GITHUB_ACTIONS_SCRIPT_EXPRESSIONS as RULE_ID;

/// Full-match patterns for constant contexts. `None` for `constantContexts`
/// selects these; an explicit list, including `[]`, replaces them.
pub(crate) const DEFAULT_CONSTANT_CONTEXTS: &[&str] = &[
    r"^github\.(repository|repository_owner|server_url|run_id|run_number|run_attempt|sha|event_name|workspace)$",
    r"^runner\.(os|arch|temp)$",
    r#"^job\.services\.[A-Za-z0-9_-]+\.ports\[(?:'[0-9]+'|"[0-9]+")\]$"#,
];

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub struct Options {
    /// `None` (option omitted) uses [`DEFAULT_CONSTANT_CONTEXTS`]. `Some` replaces
    /// that list, so `[]` flags every expression.
    pub(crate) constant_contexts: Option<Vec<String>>,
}

pub use analyze::{check_source, gha_kind};

pub fn compile_patterns(opts: &Options) -> Result<Vec<Regex>> {
    let configured = opts
        .constant_contexts
        .clone()
        .unwrap_or_else(default_constant_contexts);
    configured
        .into_iter()
        .map(|pattern| {
            Regex::new(&pattern).map_err(|err| {
                anyhow::anyhow!(
                    "{RULE_ID} constantContexts pattern `{pattern}` is not a valid regex: {err}"
                )
            })
        })
        .collect()
}

fn default_constant_contexts() -> Vec<String> {
    DEFAULT_CONSTANT_CONTEXTS
        .iter()
        .map(|pattern| (*pattern).to_string())
        .collect()
}

pub use no_mistakes_actions_engine::reusable_reference::interpolated_expression_end;

#[cfg(test)]
mod tests;
