use crate::codebase::dependencies::extract::is_indexable;
use crate::config::v2::schema::NoMistakesConfig;
use anyhow::Result;
use no_mistakes_rule_kernel::finding::RuleFinding;
use std::path::{Path, PathBuf};

mod aggregate;
pub(crate) use aggregate::{check_with_facts_for_aggregate, target_roots};
pub use no_mistakes_playwright::nextjs_no_api_routes::{
    finding_for_file, is_nextjs_api_route, RULE_ID,
};

pub fn check(root: &Path, config: &NoMistakesConfig) -> Result<Vec<RuleFinding>> {
    let root = crate::codebase::ts_resolver::normalize_path(root);
    let files =
        crate::codebase::ts_source::discover_files(&root, &config.filesystem.skip_directories);
    let files: Vec<_> = files
        .into_iter()
        .filter(|path| is_indexable(path))
        .collect();
    check_files(&root, config, &files)
}

fn check_files(
    root: &Path,
    config: &NoMistakesConfig,
    files: &[PathBuf],
) -> Result<Vec<RuleFinding>> {
    aggregate::check_files(root, config, files)
}

#[cfg(test)]
mod tests;
