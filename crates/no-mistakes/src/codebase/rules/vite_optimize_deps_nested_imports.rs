//! Opt-in check for Vite `optimizeDeps.include` entries shaped `parent > child`.

use crate::codebase::ts_source::SourceStore;
use crate::config::v2::NoMistakesConfig;
use anyhow::Result;
use no_mistakes_rule_kernel::finding::RuleFinding;
use std::path::{Path, PathBuf};

pub const RULE_ID: &str = "vite-optimize-deps-nested-imports";

super::borrowed_source_rule_entrypoints!();

pub(crate) fn check_with_files_sources_and_deferred_suppression(
    root: &Path,
    config: &NoMistakesConfig,
    all_files: &[PathBuf],
    sources: &SourceStore,
    defer_suppression: bool,
) -> Result<Vec<RuleFinding>> {
    (super::rule_set::web().vite_check_prepared)(
        root,
        config,
        all_files,
        sources,
        defer_suppression,
    )
}
