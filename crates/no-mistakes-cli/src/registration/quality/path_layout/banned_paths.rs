use anyhow::Result;
use no_mistakes_core::codebase::rules::{
    file_allowed_by_roots_and_skip, path_filter, selected_files, skip_dir_set, target_roots,
};
use no_mistakes_core::config::v2::NoMistakesConfig;
use no_mistakes_rule_kernel::finding::RuleFinding;
use no_mistakes_rules_quality::banned_paths::{scan, Options, RULE_ID};
use std::path::{Path, PathBuf};

pub(crate) fn check_with_files(
    root: &Path,
    config: &NoMistakesConfig,
    all_files: &[PathBuf],
) -> Result<Vec<RuleFinding>> {
    selected_files::run_parallel_rule_applications(config, RULE_ID, &|rule| {
        let opts: Options = rule.try_rule_options()?;
        let target_roots = target_roots(root, config, rule);
        let skip = skip_dir_set(config);
        let files: Vec<PathBuf> = all_files
            .iter()
            .filter(|p| {
                if rule.applies_to_repository() && p.starts_with(root) {
                    true
                } else {
                    file_allowed_by_roots_and_skip(root, &skip, p, &target_roots)
                }
            })
            .cloned()
            .collect();
        let files = path_filter::filter_rule_files(root, config, rule, &files)?;
        scan(root, &opts, &files, &target_roots)
    })
}
