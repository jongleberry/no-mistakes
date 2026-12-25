//! The folders that the rule itself names, which `skipDirectories` cannot drop.

use crate::config::v2::NoMistakesConfig;
use std::path::{Path, PathBuf};

/// The target roots of every entry of the rule, plus the folders their
/// `include` names under the repository root and under each target root.
pub(crate) fn named_roots(
    root: &Path,
    config: &NoMistakesConfig,
    files: &[PathBuf],
) -> Vec<PathBuf> {
    let mut roots = Vec::new();
    for rule in config.rule_applications(super::super::RULE_ID) {
        let targets = crate::codebase::rules::target_roots(root, config, rule);
        for base in std::iter::once(root).chain(targets.iter().map(PathBuf::as_path)) {
            for include in &rule.include {
                crate::check_discovery::preserved_roots::push_include_preserved_roots_from_files(
                    &mut roots,
                    base,
                    include,
                    &config.filesystem.skip_directories,
                    files,
                );
            }
        }
        roots.extend(targets);
    }
    roots.sort();
    roots.dedup();
    roots
}
