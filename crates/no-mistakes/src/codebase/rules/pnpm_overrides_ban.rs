use super::manifest_analysis::ClassifiedFinding;
use crate::codebase::ts_source::discover_files;
use crate::config::v2::NoMistakesConfig;
use anyhow::Result;
use no_mistakes_rule_kernel::finding::RuleFinding;
use rayon::prelude::*;
use std::path::{Path, PathBuf};

mod included;

mod unavailable_includes;

pub use no_mistakes_rules_quality::pnpm_overrides_ban::RULE_ID;
pub fn check(root: &Path, config: &NoMistakesConfig) -> Result<Vec<RuleFinding>> {
    let files = discover_files(root, &config.filesystem.skip_directories);
    check_with_files(root, config, &files)
}

super::borrowed_source_rule_entrypoints!();
mod effort;
pub(crate) use effort::check_with_files_sources_and_deferred_suppression;
pub use effort::diagnostics_with_files_and_sources;

mod scan;

#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
mod tests;
