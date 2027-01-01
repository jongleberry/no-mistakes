use anyhow::Result;
use no_mistakes_core::codebase::rules::file_diagnostics::{self, FileRuleInputs};
use no_mistakes_core::codebase::ts_source::SourceStore;
use no_mistakes_core::config::v2::NoMistakesConfig;
use no_mistakes_rule_kernel::file_diagnostics::AnalysisDiagnostics;
use no_mistakes_rules_quality::structured_config_policy::{scan, Options, RULE_ID};
use std::path::{Path, PathBuf};

pub(crate) fn diagnostics_with_files_and_sources(
    root: &Path,
    config: &NoMistakesConfig,
    all_files: &[PathBuf],
    sources: &SourceStore,
    defer_suppression: bool,
) -> Result<AnalysisDiagnostics> {
    file_diagnostics::classified_applications::<Options>(
        FileRuleInputs {
            root,
            config,
            files: all_files,
            sources,
            defer_suppression,
        },
        RULE_ID,
        |options, files, scope, roots| scan(root, options, files, scope, roots, sources),
    )
}
