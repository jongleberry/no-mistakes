use crate::codebase::check_facts::CheckFactMap;
use crate::codebase::config::InferredRoots;
use crate::codebase::dependencies::extract::is_indexable;
use crate::config::v2::schema::NoMistakesConfig;
use anyhow::Result;
pub use no_mistakes_playwright::nextjs_no_api_routes::{
    finding_for_file, is_nextjs_api_route, RULE_ID,
};
use no_mistakes_rule_kernel::finding::RuleFinding;
use std::path::{Path, PathBuf};

pub fn check(root: &Path, config: &NoMistakesConfig) -> Result<Vec<RuleFinding>> {
    let root = crate::codebase::ts_resolver::normalize_path(root);
    let files =
        crate::codebase::ts_source::discover_files(&root, &config.filesystem.skip_directories);
    let files: Vec<_> = files
        .into_iter()
        .filter(|path| is_indexable(path))
        .collect();
    (super::rule_set::web().nextjs_api_routes_check_files)(&root, config, &files)
}

pub(crate) fn check_with_facts_for_aggregate(
    root: &Path,
    config: &NoMistakesConfig,
    shared: &CheckFactMap,
    inferred_roots: Option<&InferredRoots>,
    defer_suppression: bool,
) -> Result<Vec<RuleFinding>> {
    (super::rule_set::web().nextjs_api_routes_check_aggregate)(
        root,
        config,
        shared,
        inferred_roots,
        defer_suppression,
    )
}

#[doc(hidden)]
pub fn target_roots(
    root: &Path,
    config: &NoMistakesConfig,
    inferred_roots: Option<&InferredRoots>,
) -> Vec<PathBuf> {
    let mut inferred_roots = inferred_roots.cloned().unwrap_or_default();
    let mut roots: Vec<_> = config
        .rule_applications(RULE_ID)
        .into_iter()
        .flat_map(|rule| super::target_roots_with_inferred(root, config, rule, &mut inferred_roots))
        .collect();
    roots.sort();
    roots.dedup();
    roots
}
