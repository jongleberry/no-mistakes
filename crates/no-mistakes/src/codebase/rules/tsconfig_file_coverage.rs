use crate::codebase::ts_source::SourceStore;
use crate::config::v2::{schema::RuleDef, NoMistakesConfig};
use anyhow::Result;
use no_mistakes_rule_kernel::finding::RuleFinding;
use std::path::{Path, PathBuf};

pub const RULE_ID: &str = "tsconfig-file-coverage";

pub(crate) fn validate_rule(rule: &RuleDef) -> Result<()> {
    (super::rule_set::graph_policy()
        .boundary
        .tsconfig_coverage_validate)(rule)
}

/// Run coverage against `all_files`. The filesystem dispatcher passes the
/// tracked inventory so untracked scratch files are omitted. Direct callers
/// should pass `snapshot.tracked_paths_from(files)` when a discovery snapshot
/// is available; otherwise this uses the supplied list unchanged.
pub(crate) fn check_with_files(
    root: &Path,
    config: &NoMistakesConfig,
    all_files: &[PathBuf],
) -> Result<Vec<RuleFinding>> {
    let sources = super::source_store_for_files(all_files);
    check_with_files_and_sources(root, config, all_files, &sources)
}

pub(crate) fn check_with_files_and_sources(
    root: &Path,
    config: &NoMistakesConfig,
    all_files: &[PathBuf],
    sources: &SourceStore,
) -> Result<Vec<RuleFinding>> {
    (super::rule_set::graph_policy()
        .boundary
        .tsconfig_coverage_check)(root, config, all_files, sources)
}
