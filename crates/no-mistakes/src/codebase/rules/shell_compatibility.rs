use super::github_actions_host::NoMistakesActionsHost;
use crate::codebase::ts_source::SourceStore;
use crate::config::v2::NoMistakesConfig;
use anyhow::Result;
use no_mistakes_rule_kernel::file_diagnostics::AnalysisDiagnostics;
use no_mistakes_rule_kernel::finding::RuleFinding;
use std::path::{Path, PathBuf};

pub use no_mistakes_actions_engine::ids::{BASH_EMPTY_ARRAY_NOUNSET, ZSH_READONLY_PARAMETER};

pub fn bash_diagnostics_with_files_and_sources(
    root: &Path,
    config: &NoMistakesConfig,
    files: &[PathBuf],
    sources: &SourceStore,
    defer_suppression: bool,
) -> Result<AnalysisDiagnostics> {
    let host = NoMistakesActionsHost::new(root, config, sources);
    (super::rule_set::actions().bash_empty_array_nounset.diagnostics)(&host, files, defer_suppression)
}

pub(crate) fn check_with_sources(
    id: &str,
    root: &Path,
    config: &NoMistakesConfig,
    files: &[PathBuf],
    sources: &SourceStore,
) -> Result<Vec<RuleFinding>> {
    let rules = super::rule_set::actions();
    let rule = if id == BASH_EMPTY_ARRAY_NOUNSET {
        &rules.bash_empty_array_nounset
    } else {
        &rules.zsh_readonly_parameter
    };
    let host = NoMistakesActionsHost::new(root, config, sources);
    (rule.diagnostics)(&host, files, true).map(|output| output.findings)
}
