use super::{scan, NoMistakesConfig, Options, Path, PathBuf, Result, RULE_ID};

pub(crate) fn diagnostics_with_files_and_sources(
    root: &Path,
    config: &NoMistakesConfig,
    all_files: &[PathBuf],
    sources: &no_mistakes_core::codebase::ts_source::SourceStore,
    defer_suppression: bool,
) -> Result<no_mistakes_rule_kernel::file_diagnostics::AnalysisDiagnostics> {
    no_mistakes_core::codebase::rules::manifest_analysis::collect(
        root,
        config,
        RULE_ID,
        sources,
        defer_suppression,
        |rule| {
            let opts: Options = rule.try_rule_options()?;
            let target_roots = no_mistakes_core::codebase::rules::target_roots(root, config, rule);
            let rule_filter = no_mistakes_core::codebase::rules::path_filter::RulePathFilter::new(
                root, config, rule,
            )?;
            let skip = no_mistakes_core::codebase::rules::skip_dir_set(config);
            let files: Vec<PathBuf> = all_files
                .iter()
                .filter(|p| {
                    no_mistakes_core::codebase::rules::file_allowed_by_roots_and_skip(
                        root,
                        &skip,
                        p,
                        &target_roots,
                    )
                })
                .cloned()
                .collect();
            let files = no_mistakes_core::codebase::rules::path_filter::filter_rule_files(
                root, config, rule, &files,
            )?;
            Ok(scan::scan(
                root,
                &opts,
                &files,
                &target_roots,
                &rule_filter,
                sources,
            ))
        },
    )
}
