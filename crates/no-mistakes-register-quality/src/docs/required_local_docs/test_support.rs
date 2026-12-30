use super::Options;
use no_mistakes_core::config::v2::NoMistakesConfig;
use no_mistakes_rule_kernel::finding::RuleFinding;
use std::path::{Path, PathBuf};

pub(super) fn scan_with_config(
    root: &Path,
    config: &NoMistakesConfig,
    opts: &Options,
    files: &[PathBuf],
) -> Vec<RuleFinding> {
    super::scan_with_config_file(
        root,
        opts,
        files,
        no_mistakes_core::codebase::rules::configured_root::config_file_for_finding(root, config),
    )
}
