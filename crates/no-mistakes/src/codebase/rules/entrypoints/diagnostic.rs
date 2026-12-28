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
