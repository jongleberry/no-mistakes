use super::{diagnostics_with_files_and_sources, selection, Options};
use anyhow::Result;
use no_mistakes_core::codebase::rules::{source_store_for_files, target_roots};
use no_mistakes_core::codebase::ts_resolver::normalize_path;
use no_mistakes_core::codebase::ts_source::discover_with_extensions;
use no_mistakes_core::config::v2::NoMistakesConfig;
use no_mistakes_rule_kernel::finding::RuleFinding;
use std::collections::BTreeSet;
use std::path::Path;

pub(crate) fn check(
    root: &Path,
    config: &NoMistakesConfig,
    rule_id: &str,
) -> Result<Vec<RuleFinding>> {
    let normalized_root = normalize_path(root);
    let root = normalized_root.as_path();
    let mut selected = config.clone();
    selected.rules.retain(|rule| rule.rule == rule_id);
    let mut roots = BTreeSet::new();
    for rule in selected.rule_applications(rule_id) {
        let opts: Options = rule.try_rule_options()?;
        roots.extend(selection::normalize_roots(
            root,
            &target_roots(root, config, rule),
            &opts.roots,
        ));
    }
    let mut files: Vec<_> = roots
        .into_iter()
        .flat_map(|root| {
            discover_with_extensions(&root, &config.filesystem.skip_directories, &["rs"])
        })
        .collect();
    files.sort();
    files.dedup();
    let sources = source_store_for_files(&files);
    diagnostics_with_files_and_sources(root, &selected, &files, &sources, false)
        .map(|output| output.findings)
}
