use anyhow::Result;
use no_mistakes_core::codebase::rules::manifest_analysis::ClassifiedFinding;
use no_mistakes_core::codebase::rules::source_store_for_files;
use no_mistakes_core::codebase::ts_source::discover_files;
use no_mistakes_core::config::v2::NoMistakesConfig;
use no_mistakes_rule_kernel::finding::RuleFinding;
pub use no_mistakes_rules_quality::pnpm_overrides_ban::RULE_ID;
use rayon::prelude::*;
use std::path::{Path, PathBuf};

mod effort;
pub mod included;
mod scan;
pub mod unavailable_includes;

pub use effort::diagnostics_with_files_and_sources;

pub(crate) fn check(root: &Path, config: &NoMistakesConfig) -> Result<Vec<RuleFinding>> {
    let files = discover_files(root, &config.filesystem.skip_directories);
    let sources = source_store_for_files(&files);
    diagnostics_with_files_and_sources(root, config, &files, &sources, false)
        .map(|output| output.findings)
}
