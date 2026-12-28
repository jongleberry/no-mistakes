use crate::codebase::analysis_session::AnalysisSession;
use crate::codebase::ts_source::SourceStore;
use crate::config::v2::NoMistakesConfig;
use anyhow::Result;
use no_mistakes_rule_kernel::config::rules::entry_message::with_message;
use no_mistakes_rule_kernel::finding::RuleFinding;
pub use no_mistakes_testing_engine::ids::TEST_FIXTURE_SIZE_CAP as RULE_ID;
use std::path::{Path, PathBuf};

#[doc(hidden)]
pub fn check_with_files(
    root: &Path,
    config: &NoMistakesConfig,
    all_files: &[PathBuf],
) -> Result<Vec<RuleFinding>> {
    let sources = super::source_store_for_files(all_files);
    check_with_files_and_sources(root, config, all_files, &sources, false, None)
}

#[doc(hidden)]
pub fn check_with_files_and_sources(
    root: &Path,
    config: &NoMistakesConfig,
    all_files: &[PathBuf],
    sources: &SourceStore,
    defer_suppression: bool,
    session: Option<&AnalysisSession>,
) -> Result<Vec<RuleFinding>> {
    super::selected_files::run_parallel_rule_applications(config, RULE_ID, &|rule| {
        let target_roots = super::target_roots(root, config, rule);
        let skip = super::skip_dir_set(config);
        let files: Vec<PathBuf> = all_files
            .iter()
            .filter(|path| super::file_allowed_by_roots_and_skip(root, &skip, path, &target_roots))
            .cloned()
            .collect();
        let files = super::path_filter::filter_rule_files(root, config, rule, &files)?;
        let (mut findings, stale) =
            (super::rule_set::testing()
                .test_fixture_size_cap
                .check_application)(root, config, rule, &files, sources, session)?;
        if let Some(message) = rule.message.as_deref() {
            for finding in &mut findings {
                finding.message = with_message(Some(message), std::mem::take(&mut finding.message));
            }
        }
        if !defer_suppression {
            super::suppression::suppress_rule_findings_with_sources(root, &mut findings, sources);
        }
        findings.extend(stale);
        Ok(findings)
    })
}
