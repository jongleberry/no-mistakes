use crate::config::v2::{schema::RuleDef, NoMistakesConfig};
use anyhow::Result;
use std::{
    collections::HashSet,
    path::{Path, PathBuf},
};

pub(super) fn path_regex_capture_files(
    root: &Path,
    config: &NoMistakesConfig,
    rule: &RuleDef,
    sources: &crate::codebase::ts_source::SourceStore,
    skip: &HashSet<&str>,
    target_roots: &[PathBuf],
    files: &[PathBuf],
) -> Result<Vec<PathBuf>> {
    let mut extras = Vec::new();
    for path in sources.inventory().non_file_path_entry_paths() {
        if crate::codebase::rules::file_allowed_by_roots_and_skip(root, skip, &path, target_roots) {
            extras.push(path);
        }
    }
    let extras =
        crate::codebase::rules::path_filter::filter_rule_files(root, config, rule, &extras)?;
    let mut entries = files.to_vec();
    entries.extend(extras);
    entries.sort();
    entries.dedup();
    Ok(entries)
}
