use super::file_diagnostics::{application, sorted, InputUncertainty};
use crate::codebase::ts_source::{discover_files, SourceStore};
use crate::config::v2::NoMistakesConfig;
use anyhow::Result;
use no_mistakes_rule_kernel::file_diagnostics::AnalysisDiagnostics;
use no_mistakes_rule_kernel::finding::RuleFinding;
pub use no_mistakes_testing_engine::ids::TEST_NO_DEPENDENCY_PINS as RULE_ID;
use rayon::prelude::*;
use std::path::{Path, PathBuf};

pub fn check(root: &Path, config: &NoMistakesConfig) -> Result<Vec<RuleFinding>> {
    let files = discover_files(root, &config.filesystem.skip_directories);
    check_with_files(root, config, &files)
}

#[doc(hidden)]
pub fn check_with_files(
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
    let outputs: Result<Vec<_>> = config
        .rule_applications(RULE_ID)
        .into_par_iter()
        .map(|rule| {
            let (scope, _) =
                super::selected_files::rule_scope_files_with_roots(root, config, rule, all_files);
            let files = super::path_filter::filter_rule_files(root, config, rule, &scope)?;
            let findings = (super::rule_set::testing()
                .test_no_dependency_pins
                .scan_with_sources)(root, rule, &files, sources)?;
            application(
                root,
                sources,
                config,
                rule,
                findings,
                defer_suppression,
                InputUncertainty::Read,
            )
        })
        .collect();
    let mut diagnostics = AnalysisDiagnostics::default();
    for output in outputs? {
        diagnostics.append(output);
    }
    Ok(sorted(diagnostics))
}
