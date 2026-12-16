use crate::config::v2::NoMistakesConfig;
use anyhow::Result;
use no_mistakes_rule_kernel::finding::RuleFinding;
use no_mistakes_rules_quality::banned_paths::scan;
pub use no_mistakes_rules_quality::banned_paths::RULE_ID;
pub(crate) use no_mistakes_rules_quality::banned_paths::{compile_bans, Options};
use std::path::{Path, PathBuf};

pub(crate) fn check_with_files(
    root: &Path,
    config: &NoMistakesConfig,
    all_files: &[PathBuf],
) -> Result<Vec<RuleFinding>> {
    super::selected_files::run_parallel_rule_applications(config, RULE_ID, &|rule| {
        let opts: Options = rule.try_rule_options()?;
        let target_roots = super::target_roots(root, config, rule);
        let skip = super::skip_dir_set(config);
        let files: Vec<PathBuf> = all_files
            .iter()
            .filter(|p| {
                if rule.applies_to_repository() && p.starts_with(root) {
                    true
                } else {
                    super::file_allowed_by_roots_and_skip(root, &skip, p, &target_roots)
                }
            })
            .cloned()
            .collect();
        let files = super::path_filter::filter_rule_files(root, config, rule, &files)?;
        scan(root, &opts, &files, &target_roots)
    })
}

#[cfg(all(test, any(nm_shard_all, nm_shard_1)))]
mod tests;
