macro_rules! prepared_source_rule_entrypoints {
    (with_check) => {
        pub fn check(
            root: &std::path::Path,
            config: &crate::config::v2::NoMistakesConfig,
        ) -> anyhow::Result<Vec<no_mistakes_rule_kernel::finding::RuleFinding>> {
            let files = crate::codebase::ts_source::discover_files(
                root,
                &config.filesystem.skip_directories,
            );
            check_with_files(root, config, &files)
        }
        super::prepared_source_rule_entrypoints!();
    };
    () => {
        super::diagnostic_source_rule_entrypoints!();
        #[doc(hidden)]
        pub fn diagnostics_with_files_and_sources(
            root: &std::path::Path,
            config: &crate::config::v2::NoMistakesConfig,
            all_files: &[std::path::PathBuf],
            sources: &crate::codebase::ts_source::SourceStore,
            defer_suppression: bool,
        ) -> anyhow::Result<no_mistakes_rule_kernel::file_diagnostics::AnalysisDiagnostics> {
            diagnostics_prepared(root, config, all_files, sources, None, defer_suppression)
        }
    };
}
pub(crate) use prepared_source_rule_entrypoints;

macro_rules! masked_diagnostic_rule_entrypoints {
    ($compile:ident, $is_file:ident, $scan:path) => {
        super::prepared_source_rule_entrypoints!();
        #[doc(hidden)]
        pub fn diagnostics_prepared(
            root: &std::path::Path,
            config: &crate::config::v2::NoMistakesConfig,
            all_files: &[std::path::PathBuf],
            sources: &crate::codebase::ts_source::SourceStore,
            session: Option<&crate::codebase::analysis_session::AnalysisSession>,
            defer_suppression: bool,
        ) -> anyhow::Result<no_mistakes_rule_kernel::file_diagnostics::AnalysisDiagnostics> {
            let req = super::masked_source::MaskedRuleRequest {
                root,
                config,
                rule_id: RULE_ID,
                all_files,
                sources,
                session,
                defer_suppression,
            };
            super::masked_source::run_masked_diagnostics(
                req,
                $is_file,
                |r, c, rule, s| {
                    let mut opts = $compile(rule.try_rule_options()?)?;
                    opts.allow.setup(r, c, rule, s);
                    Ok(opts)
                },
                |opts| &opts.allow,
                $scan,
            )
        }
    };
}
pub(crate) use masked_diagnostic_rule_entrypoints;
