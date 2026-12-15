use crate::codebase::ts_source::SourceStore;
use crate::config::v2::NoMistakesConfig;
use anyhow::Result;
use no_mistakes_rule_kernel::finding::RuleFinding;
pub use no_mistakes_rules_testing::test_fixture_size_cap::{
    compile_options, scan_file, Options, RULE_ID,
};
use rayon::prelude::*;
use std::path::{Path, PathBuf};

pub(crate) fn check_with_files(
    root: &Path,
    config: &NoMistakesConfig,
    all_files: &[PathBuf],
) -> Result<Vec<RuleFinding>> {
    let sources = super::source_store_for_files(all_files);
    check_with_files_and_sources(root, config, all_files, &sources, false)
}

pub(crate) fn check_with_files_and_sources(
    root: &Path,
    config: &NoMistakesConfig,
    all_files: &[PathBuf],
    sources: &SourceStore,
    defer_suppression: bool,
) -> Result<Vec<RuleFinding>> {
    super::selected_files::run_parallel_rule_applications(config, RULE_ID, &|rule| {
        let opts: Options = rule.try_rule_options()?;
        let compiled = compile_options(&opts)?;
        if compiled.threshold.is_none() {
            return Ok(Vec::new());
        }
        let target_roots = super::target_roots(root, config, rule);
        let skip = super::skip_dir_set(config);
        let files: Vec<PathBuf> = all_files
            .iter()
            .filter(|path| super::file_allowed_by_roots_and_skip(root, &skip, path, &target_roots))
            .cloned()
            .collect();
        let files = super::path_filter::filter_rule_files(root, config, rule, &files)?;
        let mut findings: Vec<_> = files
            .par_iter()
            .flat_map(|path| scan_file(root, path, &compiled, sources))
            .collect();
        if let Some(message) = rule.message.as_deref() {
            for finding in &mut findings {
                finding.message = format!("{message} {}", finding.message);
            }
        }
        if !defer_suppression {
            super::suppression::suppress_rule_findings_with_sources(root, &mut findings, sources);
        }
        Ok(findings)
    })
}

#[cfg(test)]
mod tests;
