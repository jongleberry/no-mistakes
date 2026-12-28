use anyhow::Result;
use no_mistakes_core::codebase::rules::{selected_files, selected_rule_files};
use no_mistakes_core::codebase::ts_source::discover_files;
use no_mistakes_core::config::v2::NoMistakesConfig;
use no_mistakes_rule_kernel::finding::RuleFinding;
use no_mistakes_rules_quality::strict_package_layout::{scan, Options, RULE_ID};
use std::path::{Path, PathBuf};

pub(crate) fn check(root: &Path, config: &NoMistakesConfig) -> Result<Vec<RuleFinding>> {
    let files = discover_files(root, &config.filesystem.skip_directories);
    check_with_files(root, config, &files)
}

pub(crate) fn check_with_files(
    root: &Path,
    config: &NoMistakesConfig,
    all_files: &[PathBuf],
) -> Result<Vec<RuleFinding>> {
    selected_files::run_parallel_rule_applications(config, RULE_ID, &|rule| {
        let opts: Options = rule.try_rule_options()?;
        let files = selected_rule_files(root, config, rule, all_files)?;
        Ok(scan(root, &opts, &files))
    })
}
