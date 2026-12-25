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

/// Schema rules with one `schemaCatalogPath` and allow entries whose stale findings point at
/// the config. The rule module supplies `Options`, `compile`, `evaluate`, and `RULE_ID`.
macro_rules! schema_rule_with_config_entries {
    () => {
        super::prepared_rule_entrypoints!(super::check_prepared_schema_rule, compile_applications);

        fn compile_applications(
            config: &crate::config::v2::NoMistakesConfig,
        ) -> anyhow::Result<()> {
            for rule in config.rule_applications(RULE_ID) {
                let options: Options = rule.try_rule_options()?;
                compile(&options, rule.message.clone())?;
            }
            Ok(())
        }

        pub(crate) fn check_with_files_sources_and_facts(
            root: &std::path::Path,
            config: &crate::config::v2::NoMistakesConfig,
            _files: &[std::path::PathBuf],
            sources: &crate::codebase::ts_source::SourceStore,
            facts: &crate::codebase::check_facts::CheckFactMap,
        ) -> anyhow::Result<Vec<super::RuleFinding>> {
            super::catalog_rule::run_catalog_rule(
                root,
                config,
                facts,
                RULE_ID,
                |rule| {
                    let options: Options = rule.try_rule_options()?;
                    let entries =
                        super::config_diagnostic::config_entries(root, config, sources, rule);
                    let compiled =
                        compile(&options, rule.message.clone())?.with_config_entries(entries);
                    Ok((options.schema_catalog_path, compiled))
                },
                |compiled, catalog, path| evaluate(&compiled, catalog, path),
            )
        }
    };
}
pub(crate) use schema_rule_with_config_entries;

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

macro_rules! masked_source_rule_entrypoints {
    ($compile:ident, $is_file:ident, $check:path) => {
        super::borrowed_source_rule_entrypoints!();
        pub(crate) fn check_with_files_sources_and_deferred_suppression(
            root: &std::path::Path,
            config: &crate::config::v2::NoMistakesConfig,
            all_files: &[std::path::PathBuf],
            sources: &crate::codebase::ts_source::SourceStore,
            defer_suppression: bool,
        ) -> anyhow::Result<Vec<super::RuleFinding>> {
            let mut findings = Vec::new();
            for rule in config.rule_applications(RULE_ID) {
                let mut opts = $compile(rule.try_rule_options()?)?;
                opts.allow.setup(root, config, rule, sources);
                let files = super::selected_rule_files_matching_with_sources(
                    root, config, rule, all_files, sources, $is_file,
                )?;
                findings.extend(super::scan_masked_files(
                    root,
                    &opts,
                    &files,
                    sources,
                    defer_suppression,
                    $check,
                ));
                findings.extend(opts.allow.finish(root, sources));
            }
            super::sort_findings(&mut findings);
            Ok(findings)
        }
    };
}
pub(crate) use masked_source_rule_entrypoints;

macro_rules! prepared_source_rule_entrypoints {
    (with_check) => {
        pub fn check(root: &std::path::Path, config: &crate::config::v2::NoMistakesConfig) -> anyhow::Result<Vec<no_mistakes_rule_kernel::finding::RuleFinding>> {
            let files = crate::codebase::ts_source::discover_files(root, &config.filesystem.skip_directories);
            check_with_files(root, config, &files)
        }
        super::prepared_source_rule_entrypoints!();
    };
    () => {
        super::diagnostic_source_rule_entrypoints!();
        #[doc(hidden)]
        pub fn diagnostics_with_files_and_sources(
            root: &std::path::Path, config: &crate::config::v2::NoMistakesConfig,
            all_files: &[std::path::PathBuf], sources: &crate::codebase::ts_source::SourceStore, defer_suppression: bool,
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
            root: &std::path::Path, config: &crate::config::v2::NoMistakesConfig,
            all_files: &[std::path::PathBuf], sources: &crate::codebase::ts_source::SourceStore,
            session: Option<&crate::codebase::analysis_session::AnalysisSession>, defer_suppression: bool,
        ) -> anyhow::Result<no_mistakes_rule_kernel::file_diagnostics::AnalysisDiagnostics> {
            let req = super::masked_source::MaskedRuleRequest { root, config, rule_id: RULE_ID, all_files, sources, session, defer_suppression };
            super::masked_source::run_masked_diagnostics(req, $is_file, |r, c, rule, s| {
                let mut opts = $compile(rule.try_rule_options()?)?; opts.allow.setup(r, c, rule, s); Ok(opts)
            }, |opts| &opts.allow, $scan)
        }
    };
}
pub(crate) use masked_diagnostic_rule_entrypoints;
