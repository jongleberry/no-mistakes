use anyhow::Result;
use globset::{Glob, GlobSet, GlobSetBuilder};
use no_mistakes_core::codebase::ts_source::relative_slash_path;
use no_mistakes_core::config::v2::schema::RuleDef;
use no_mistakes_rule_kernel::finding::RuleFinding;
use no_mistakes_rule_kernel::validate_options::globs;

use regex::Regex;
use serde::Deserialize;
use std::path::{Path, PathBuf};

mod prefix;
mod runner;
use prefix::shell_pattern;

use runner::is_managed_runner_only;

pub const RULE_ID: &str = "no-git-identity-mutation";

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub(crate) struct Options {
    pub(crate) exclude_paths: Vec<String>,
    pub(crate) conditionally_allowed_workflows: Vec<String>,
}

mod audit;
mod commands;
mod parsed;
mod scan;
pub use audit::diagnostics_prepared;
use scan::{check_source, is_read_only_config_match};

pub fn validate_rule(rule: &RuleDef) -> Result<()> {
    let options: Options = rule.strict_rule_options()?;
    globs(&rule.rule, "excludePaths", &options.exclude_paths, |p| p)?;
    globs(
        &rule.rule,
        "conditionallyAllowedWorkflows",
        &options.conditionally_allowed_workflows,
        |p| p,
    )
}

pub(crate) fn build_exclude_globset(patterns: &[String]) -> GlobSet {
    let mut builder = GlobSetBuilder::new();
    for pat in patterns {
        if let Ok(glob) = Glob::new(pat) {
            builder.add(glob);
        }
    }
    builder.build().expect("compiled globset")
}

pub(crate) fn build_patterns() -> [Regex; 3] {
    [
        // Allow line continuations (\<newline>) between `git config` and `user.`
        shell_pattern(),
        // Array form: ['git', 'config', ..., 'user.name|email', 'value']
        Regex::new(
            r#"(?ms)[`"']git[`"'].{0,500}?[`"']config[`"']\s*,\s*(?:[`"']--[a-zA-Z0-9-]+[`"']\s*,\s*)*[`"']user\.(name|email)[`"']\s*,\s*[^,\]\)]"#,
        )
        .expect("array pattern"),
        // Helper form: git('config', ..., 'user.name|email', 'value')
        Regex::new(
            r#"(?m)(^|[^a-zA-Z0-9_])git\s*\(\s*[`"']config[`"']\s*,\s*(?:[`"']--[a-zA-Z0-9-]+[`"']\s*,\s*)*[`"']user\.(name|email)[`"']\s*,\s*[^,\]\)]"#,
        )
        .expect("helper pattern"),
    ]
}

pub(crate) fn has_shell_shebang(content: &str) -> bool {
    matches!(
        no_mistakes_actions_engine::shebang::interpreter(content).as_deref(),
        Some("sh" | "bash" | "zsh" | "fish" | "dash" | "ash" | "ksh")
    )
}

#[cfg(test)]
mod prefix_tests;
#[cfg(test)]
mod runner_tests;
#[cfg(test)]
mod tests;
