use anyhow::Result;
use no_mistakes_rule_kernel::finding::RuleFinding;
use serde::Deserialize;

mod analyze;
pub use analyze::check_parsed;

pub use no_mistakes_actions_engine::ids::GITHUB_ACTIONS_MAX_INLINE_SCRIPT_LINES as RULE_ID;

#[derive(Deserialize)]
#[serde(default, deny_unknown_fields, rename_all = "camelCase")]
pub struct Options {
    pub max_lines: usize,
}

impl Default for Options {
    fn default() -> Self {
        Self { max_lines: 10 }
    }
}

pub fn validate_options(opts: &Options) -> Result<()> {
    anyhow::ensure!(
        opts.max_lines > 0,
        "{RULE_ID} options.maxLines must be a positive integer"
    );
    Ok(())
}

#[must_use]
pub fn finding(file: &str, line: usize, message: String) -> RuleFinding {
    RuleFinding {
        causes: Vec::new(),
        uncovered_lines: Vec::new(),
        rule: RULE_ID.into(),
        file: file.into(),
        line,
        message,
        import: None,
        target: None,
    }
}

#[cfg(test)]
mod tests;
