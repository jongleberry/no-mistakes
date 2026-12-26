use super::RuleFinding;
use crate::codebase::ts_source::discover_files;
use crate::config::v2::NoMistakesConfig;
use anyhow::Result;
pub use no_mistakes_rules_testing::vitest_test_correspondence::{
    scan, scope_findings, source_candidates, Direction, DuplicateStemGroup, Options, RULE_ID,
};
use rayon::prelude::*;
use std::path::{Path, PathBuf};

pub fn check(root: &Path, config: &NoMistakesConfig) -> Result<Vec<RuleFinding>> {
    let skip = &config.filesystem.skip_directories;
    let all: Result<Vec<Vec<RuleFinding>>> = config
        .rule_applications(RULE_ID)
        .into_par_iter()
        .map(|rule| -> Result<Vec<RuleFinding>> {
            let opts: Options = rule.try_rule_options()?;
            let config_file = super::configured_root::config_file_for_rule(root, config, rule);
            let mut findings = scope_findings(&opts, &config_file);
            let target_roots = super::target_roots(root, config, rule);
            let files: Vec<PathBuf> = target_roots
                .iter()
                .flat_map(|r| discover_files(r, skip))
                .collect();
            let files = super::path_filter::filter_rule_files(root, config, rule, &files)?;
            findings.extend(scan(root, &opts, &files)?);
            Ok(findings)
        })
        .collect();
    merge(all)
}

pub(crate) fn check_with_files(
    root: &Path,
    config: &NoMistakesConfig,
    all_files: &[PathBuf],
) -> Result<Vec<RuleFinding>> {
    let all: Result<Vec<Vec<RuleFinding>>> = config
        .rule_applications(RULE_ID)
        .into_par_iter()
        .map(|rule| -> Result<Vec<RuleFinding>> {
            let opts: Options = rule.try_rule_options()?;
            let config_file = super::configured_root::config_file_for_rule(root, config, rule);
            let mut findings = scope_findings(&opts, &config_file);
            let target_roots = super::target_roots(root, config, rule);
            let skip = super::skip_dir_set(config);
            let files: Vec<PathBuf> = all_files
                .iter()
                .filter(|p| super::file_allowed_by_roots_and_skip(root, &skip, p, &target_roots))
                .cloned()
                .collect();
            let files = super::path_filter::filter_rule_files(root, config, rule, &files)?;
            findings.extend(scan(root, &opts, &files)?);
            Ok(findings)
        })
        .collect();
    merge(all)
}

fn merge(all: Result<Vec<Vec<RuleFinding>>>) -> Result<Vec<RuleFinding>> {
    let mut v: Vec<RuleFinding> = all?.into_iter().flatten().collect();
    super::sort_findings(&mut v);
    Ok(v)
}
