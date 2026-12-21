use super::manifest_analysis::ClassifiedFinding;
use crate::codebase::ts_source::{discover_files, relative_slash_path};
use crate::config::v2::NoMistakesConfig;
use anyhow::Result;
use no_mistakes_rule_kernel::finding::RuleFinding;
use rayon::prelude::*;
use serde::Deserialize;
use std::path::{Path, PathBuf};

pub use no_mistakes_rules_quality::package_json_registry_only::RULE_ID;

mod lockfile;

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub(crate) struct Options {
    pub(crate) lockfile: Option<PathBuf>,
    pub(crate) lockfile_format: Option<crate::codebase::lockfile::policy::JsLockfileFormat>,
    pub(crate) scopes: Vec<PathBuf>,
}

impl Options {
    pub(crate) fn validate(&self) -> Result<()> {
        if self.lockfile_format.is_some() && self.lockfile.is_none() {
            anyhow::bail!("{RULE_ID}: options.lockfileFormat requires options.lockfile");
        }
        Ok(())
    }
}

pub fn check(root: &Path, config: &NoMistakesConfig) -> Result<Vec<RuleFinding>> {
    let files = discover_files(root, &config.filesystem.skip_directories);
    check_with_files(root, config, &files)
}

super::borrowed_source_rule_entrypoints!();
mod effort;
pub(crate) use effort::check_with_files_sources_and_deferred_suppression;
pub use effort::diagnostics_with_files_and_sources;

mod scan;

#[cfg(all(test, any(nm_shard_all, nm_shard_1)))]
mod tests;
