pub(crate) mod options;
mod patterns;
mod scan;

use anyhow::Result;
use no_mistakes_core::codebase::analysis_session::AnalysisSession;
use no_mistakes_core::codebase::rules::{
    config_diagnostic, file_allowed_by_roots_and_skip, file_diagnostics, path_filter, skip_dir_set,
    source_access, target_roots,
};
use no_mistakes_core::codebase::ts_source::SourceStore;
use no_mistakes_core::config::v2::NoMistakesConfig;
use std::path::{Path, PathBuf};

pub const RULE_ID: &str = "doc-consistency";

pub fn diagnostics_prepared(
    root: &Path,
    config: &NoMistakesConfig,
    all_files: &[PathBuf],
    sources: &SourceStore,
    session: Option<&AnalysisSession>,
    defer_suppression: bool,
) -> Result<no_mistakes_rule_kernel::file_diagnostics::AnalysisDiagnostics> {
    source_access::collect_parallel_diagnostics(config, RULE_ID, |rule| {
        let mut opts: options::Options = rule.try_rule_options()?;
        let target_roots = target_roots(root, config, rule);
        let filter = path_filter::RulePathFilter::new(root, config, rule)?;
        opts.retain_selected_substrings(root, config, &target_roots, &filter);
        opts.declared_in = config_diagnostic::loaded_config_file(root, config, rule);
        let skip = skip_dir_set(config);
        let files: Vec<PathBuf> = all_files
            .iter()
            .filter(|path| file_allowed_by_roots_and_skip(root, &skip, path, &target_roots))
            .filter(|path| filter.is_match(path))
            .cloned()
            .collect();
        let findings = scan::scan_with_sources(root, &opts, &files, sources, session)?;
        file_diagnostics::unprefixed_read_application(
            root,
            sources,
            config,
            rule,
            findings,
            defer_suppression,
        )
    })
}

#[cfg(test)]
mod tests;
