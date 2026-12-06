use anyhow::Result;
use no_mistakes_rule_kernel::finding::RuleFinding;
use serde::Deserialize;
use std::path::{Path, PathBuf};

mod diagnostics;

pub use no_mistakes_rules_actions::checkout_credentials::RULE_ID;

/// `assumeWriteWhenUnspecified` defaults to false. Unknown option keys are rejected.
#[derive(Debug, Default, Deserialize)]
#[serde(default, rename_all = "camelCase", deny_unknown_fields)]
pub(in crate::codebase::rules) struct Options {
    assume_write_when_unspecified: bool,
    default_branch: Option<String>,
}

impl Options {
    pub(super) fn default_branch(&self) -> Result<Option<&str>> {
        let Some(branch) = self.default_branch.as_deref() else {
            return Ok(None);
        };
        let branch = branch
            .trim()
            .strip_prefix("refs/heads/")
            .unwrap_or(branch.trim());
        anyhow::ensure!(
            !branch.is_empty() && !branch.contains("${{")
                && branch != "refs/pull" && !branch.starts_with("refs/pull/")
                && branch != "HEAD" && !branch.starts_with('-')
                && git2::Reference::is_valid_name(&format!("refs/heads/{branch}")),
            "{RULE_ID}: options.defaultBranch must be a nonempty literal base branch name accepted by Git"
        );
        Ok(Some(branch))
    }
}

pub fn check(
    root: &Path,
    config: &crate::config::v2::NoMistakesConfig,
) -> Result<Vec<RuleFinding>> {
    super::check_sourced_standalone(root, config, |root, config, files| {
        super::check_with_borrowed_source_store(
            root,
            config,
            files,
            |root, config, files, sources| {
                diagnostics_with_files_and_sources(root, config, files, sources, false)
                    .map(|output| output.findings)
            },
        )
    })
}

pub(crate) fn check_with_files(
    root: &Path,
    config: &crate::config::v2::NoMistakesConfig,
    files: &[PathBuf],
) -> Result<Vec<RuleFinding>> {
    super::check_with_borrowed_source_store(root, config, files, check_with_files_and_sources)
}

pub(crate) fn check_with_files_and_sources(
    root: &Path,
    config: &crate::config::v2::NoMistakesConfig,
    files: &[PathBuf],
    sources: &crate::codebase::ts_source::SourceStore,
) -> Result<Vec<RuleFinding>> {
    // Preserve the file-rule boundary: its caller owns suppression.
    diagnostics_with_files_and_sources(root, config, files, sources, true)
        .map(|output| output.findings)
}

#[doc(hidden)]
pub use diagnostics::run as diagnostics_with_files_and_sources;

#[cfg(test)]
mod tests;
