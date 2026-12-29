/// Keep the standalone entry points of prepared SQL rules on one source/fact session.
macro_rules! prepared_rule_entrypoints {
    ($prepare:path $(, $precheck:ident)?) => {
        pub(crate) fn check_with_files(
            root: &std::path::Path,
            config: &crate::config::v2::NoMistakesConfig,
            all_files: &[std::path::PathBuf],
        ) -> anyhow::Result<Vec<super::RuleFinding>> {
            super::check_with_source_store(root, config, all_files, check_with_files_and_sources)
        }

        pub(crate) fn check_with_files_and_sources(
            root: &std::path::Path,
            config: &crate::config::v2::NoMistakesConfig,
            all_files: &[std::path::PathBuf],
            sources: &std::sync::Arc<crate::codebase::ts_source::SourceStore>,
        ) -> anyhow::Result<Vec<super::RuleFinding>> {
            if let Some(result) = super::standalone_migration::check(
                root, config, all_files, sources, RULE_ID, check_with_files_sources_and_facts,
            ) {
                return result;
            }
            $(let _ = $precheck(config)?;)?
            $prepare(root, config, all_files, sources, RULE_ID, check_with_files_sources_and_facts)
        }
    };
}
pub(crate) use prepared_rule_entrypoints;

/// Rules whose primary entry point is `check_with_files_and_sources`.
macro_rules! source_rule_entrypoints {
    (standalone) => {
        pub fn check(
            root: &std::path::Path,
            config: &crate::config::v2::NoMistakesConfig,
        ) -> anyhow::Result<Vec<super::RuleFinding>> {
            super::selected_files::check_complete_standalone(
                root,
                config,
                check_with_files_and_sources,
            )
        }

        super::source_rule_entrypoints!();
    };
    () => {
        pub(crate) fn check_with_files(
            root: &std::path::Path,
            config: &crate::config::v2::NoMistakesConfig,
            all_files: &[std::path::PathBuf],
        ) -> anyhow::Result<Vec<super::RuleFinding>> {
            super::check_with_borrowed_source_store(
                root,
                config,
                all_files,
                check_with_files_and_sources,
            )
        }
    };
}
pub(crate) use source_rule_entrypoints;

/// The language rules share the same source-owned and deferred-suppression entry points.
macro_rules! borrowed_source_rule_entrypoints {
    () => {
        super::borrowed_source_rule_entrypoints!(false);
    };
    ($defer:expr) => {
        pub fn check_with_files(
            root: &std::path::Path,
            config: &crate::config::v2::NoMistakesConfig,
            all_files: &[std::path::PathBuf],
        ) -> anyhow::Result<Vec<super::RuleFinding>> {
            super::check_with_borrowed_source_store(
                root,
                config,
                all_files,
                check_with_files_and_sources,
            )
        }

        pub(crate) fn check_with_files_and_sources(
            root: &std::path::Path,
            config: &crate::config::v2::NoMistakesConfig,
            all_files: &[std::path::PathBuf],
            sources: &crate::codebase::ts_source::SourceStore,
        ) -> anyhow::Result<Vec<super::RuleFinding>> {
            check_with_files_sources_and_deferred_suppression(
                root, config, all_files, sources, $defer,
            )
        }
    };
}
pub(crate) use borrowed_source_rule_entrypoints;

/// Required source rules expose the same two diagnostic channels at every boundary.
macro_rules! diagnostic_source_rule_entrypoints {
    () => {
        super::diagnostic_source_rule_entrypoints!(false);
    };
    ($defer:expr) => {
        super::borrowed_source_rule_entrypoints!($defer);

        pub(crate) fn check_with_files_sources_and_deferred_suppression(
            root: &std::path::Path,
            config: &crate::config::v2::NoMistakesConfig,
            files: &[std::path::PathBuf],
            sources: &crate::codebase::ts_source::SourceStore,
            defer_suppression: bool,
        ) -> anyhow::Result<Vec<super::RuleFinding>> {
            diagnostics_with_files_and_sources(root, config, files, sources, defer_suppression)
                .map(|output| output.findings)
        }
    };
}
pub(crate) use diagnostic_source_rule_entrypoints;

mod diagnostic;
pub(crate) use diagnostic::{
    prepared_source_rule_entrypoints, registered_borrowed_source_rule_entrypoints,
    registered_prepared_check_entrypoints,
};
