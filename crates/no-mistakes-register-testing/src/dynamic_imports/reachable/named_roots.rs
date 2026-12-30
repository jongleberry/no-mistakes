//! The folders that the rule itself names, which `skipDirectories` cannot drop.

use no_mistakes_core::config::v2::NoMistakesConfig;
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
        let targets = no_mistakes_core::codebase::rules::target_roots(root, config, rule);
        roots.extend(
            no_mistakes_core::codebase::ts_source::roots_with_own_include(
                root,
                &targets,
                &rule.include,
                &config.filesystem.skip_directories,
                files,
            ),
        );
    }
    roots.sort();
    roots.dedup();
    roots
}
