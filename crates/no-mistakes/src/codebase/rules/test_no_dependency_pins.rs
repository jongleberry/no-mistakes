use super::file_diagnostics::{classified_applications, ClassifiedInputFindings, FileRuleInputs};
use crate::codebase::ts_source::{discover_files, SourceStore};
use crate::config::v2::NoMistakesConfig;
use anyhow::Result;
use no_mistakes_rule_kernel::file_diagnostics::AnalysisDiagnostics;
use no_mistakes_rule_kernel::finding::RuleFinding;
pub use no_mistakes_rules_testing::test_no_dependency_pins::{
    compile_options, scan_with_sources, Options, PatternOption, RULE_ID,
};
use std::path::{Path, PathBuf};

pub fn check(root: &Path, config: &NoMistakesConfig) -> Result<Vec<RuleFinding>> {
    let files = discover_files(root, &config.filesystem.skip_directories);
    check_with_files(root, config, &files)
}

pub(crate) fn check_with_files(
    root: &Path,
    config: &NoMistakesConfig,
    all_files: &[PathBuf],
) -> Result<Vec<RuleFinding>> {
    let sources = super::source_store_for_files(all_files);
    diagnostics_with_files_and_sources(root, config, all_files, &sources, true)
        .map(|output| output.findings)
}

#[doc(hidden)]
pub fn diagnostics_with_files_and_sources(
    root: &Path,
    config: &NoMistakesConfig,
    all_files: &[PathBuf],
    sources: &SourceStore,
    defer_suppression: bool,
) -> Result<AnalysisDiagnostics> {
    classified_applications(
        FileRuleInputs {
            root,
            config,
            files: all_files,
            sources,
            defer_suppression,
        },
        RULE_ID,
        |opts, files, _, _| {
            Ok(ClassifiedInputFindings {
                findings: scan_with_sources(root, opts, files, sources)?,
                ..Default::default()
            })
        },
    )
}

#[cfg(all(test, any(nm_shard_all, nm_shard_1)))]
mod tests;
