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

macro_rules! registered_borrowed_source_rule_entrypoints {
    ($group:ident, $diagnostics:ident $(, $check:ident)?) => {
        $(
            pub fn check(
                root: &std::path::Path,
                config: &crate::config::v2::NoMistakesConfig,
            ) -> anyhow::Result<Vec<no_mistakes_rule_kernel::finding::RuleFinding>> {
                if config.rule_applications(RULE_ID).is_empty() {
                    return Ok(Vec::new());
                }
                (super::rule_set::quality().$group.$check)(root, config)
            }
        )?

        super::borrowed_source_rule_entrypoints!();

        pub(crate) fn check_with_files_sources_and_deferred_suppression(
            root: &std::path::Path,
            config: &crate::config::v2::NoMistakesConfig,
            all_files: &[std::path::PathBuf],
            sources: &crate::codebase::ts_source::SourceStore,
            defer_suppression: bool,
        ) -> anyhow::Result<Vec<no_mistakes_rule_kernel::finding::RuleFinding>> {
            diagnostics_with_files_and_sources(root, config, all_files, sources, defer_suppression)
                .map(|diagnostics| diagnostics.findings)
        }

        #[doc(hidden)]
        pub fn diagnostics_with_files_and_sources(
            root: &std::path::Path,
            config: &crate::config::v2::NoMistakesConfig,
            all_files: &[std::path::PathBuf],
            sources: &crate::codebase::ts_source::SourceStore,
            defer_suppression: bool,
        ) -> anyhow::Result<no_mistakes_rule_kernel::file_diagnostics::AnalysisDiagnostics> {
            if config.rule_applications(RULE_ID).is_empty() {
                return Ok(no_mistakes_rule_kernel::file_diagnostics::AnalysisDiagnostics::default());
            }
            (super::rule_set::quality().$group.$diagnostics)(
                root,
                config,
                all_files,
                sources,
                defer_suppression,
            )
        }
    };
}
pub(crate) use registered_borrowed_source_rule_entrypoints;

macro_rules! registered_prepared_check_entrypoints {
    ($group:ident, $field:ident) => {
        pub(crate) fn check_with_files(
            root: &std::path::Path,
            config: &crate::config::v2::NoMistakesConfig,
            all_files: &[std::path::PathBuf],
        ) -> anyhow::Result<Vec<no_mistakes_rule_kernel::finding::RuleFinding>> {
            if config.rule_applications(RULE_ID).is_empty() {
                return Ok(Vec::new());
            }
            let sources = super::source_store_for_files(all_files);
            check_with_files_and_sources(root, config, all_files, &sources)
        }

        pub(crate) fn check_with_files_and_sources(
            root: &std::path::Path,
            config: &crate::config::v2::NoMistakesConfig,
            all_files: &[std::path::PathBuf],
            sources: &crate::codebase::ts_source::SourceStore,
        ) -> anyhow::Result<Vec<no_mistakes_rule_kernel::finding::RuleFinding>> {
            if config.rule_applications(RULE_ID).is_empty() {
                return Ok(Vec::new());
            }
            (super::rule_set::quality().$group.$field)(root, config, all_files, sources)
        }
    };
}
pub(crate) use registered_prepared_check_entrypoints;
