pub(in crate::codebase::rules) mod options;
mod patterns;
mod scan;

use crate::config::v2::NoMistakesConfig;
use anyhow::Result;
use std::path::{Path, PathBuf};

pub const RULE_ID: &str = "doc-consistency";

super::source_rule_entrypoints!(standalone);

// The raw rule API leaves directive suppression to its caller.
pub(crate) fn check_with_files_and_sources(
    root: &Path,
    config: &crate::config::v2::NoMistakesConfig,
    files: &[PathBuf],
    sources: &crate::codebase::ts_source::SourceStore,
) -> Result<Vec<super::RuleFinding>> {
    diagnostics_prepared(root, config, files, sources, None, true).map(|result| result.findings)
}

#[doc(hidden)]
pub fn diagnostics_prepared(
    root: &Path,
    config: &NoMistakesConfig,
    all_files: &[PathBuf],
    sources: &crate::codebase::ts_source::SourceStore,
    session: Option<&crate::codebase::analysis_session::AnalysisSession>,
    defer_suppression: bool,
) -> Result<no_mistakes_rule_kernel::file_diagnostics::AnalysisDiagnostics> {
    super::source_access::collect_parallel_diagnostics(config, RULE_ID, |rule| {
        let mut opts: options::Options = rule.try_rule_options()?;
        let target_roots = super::target_roots(root, config, rule);
        let filter = super::path_filter::RulePathFilter::new(root, config, rule)?;
        opts.retain_selected_substrings(root, config, &target_roots, &filter);
        opts.declared_in = super::config_diagnostic::loaded_config_file(root, config, rule);
        let skip = super::skip_dir_set(config);
        let files: Vec<PathBuf> = all_files
            .iter()
            .filter(|path| super::file_allowed_by_roots_and_skip(root, &skip, path, &target_roots))
            .filter(|path| filter.is_match(path))
            .cloned()
            .collect();
        let findings = scan::scan_with_sources(root, &opts, &files, sources, session)?;
        super::file_diagnostics::application(
            root,
            sources,
            config,
            rule,
            findings,
            defer_suppression,
            super::file_diagnostics::InputUncertainty::Read,
        )
    })
}

#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
mod tests;
