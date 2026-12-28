use anyhow::Result;
use no_mistakes_core::codebase::rules::manifest_analysis::ClassifiedFinding;
use no_mistakes_core::codebase::rules::source_store_for_files;
use no_mistakes_core::codebase::ts_source::{discover_files, relative_slash_path};
use no_mistakes_core::config::v2::NoMistakesConfig;
use no_mistakes_rule_kernel::finding::RuleFinding;
pub(crate) use no_mistakes_rules_quality::package_json_registry_only::RULE_ID;
use rayon::prelude::*;
use serde::Deserialize;
use std::path::{Path, PathBuf};

mod effort;
mod lockfile;
pub(crate) mod scan;

pub(crate) use effort::diagnostics_with_files_and_sources;

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub(crate) struct Options {
    pub(crate) lockfile: Option<PathBuf>,
    pub(crate) lockfile_format:
        Option<no_mistakes_core::codebase::lockfile::policy::JsLockfileFormat>,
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

pub(crate) fn check(root: &Path, config: &NoMistakesConfig) -> Result<Vec<RuleFinding>> {
    let files = discover_files(root, &config.filesystem.skip_directories);
    let sources = source_store_for_files(&files);
    diagnostics_with_files_and_sources(root, config, &files, &sources, false)
        .map(|output| output.findings)
}
