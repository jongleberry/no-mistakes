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

/// Catalog shape rules auditing one `allow` list of column entries share their
/// compile pass and check body; only the rule crate's types differ.
macro_rules! column_allowance_shape_rule {
    ($compile:path, $evaluate:path, $options:ty) => {
        fn compile_applications(
            config: &crate::config::v2::NoMistakesConfig,
        ) -> anyhow::Result<()> {
            for rule in config.rule_applications(RULE_ID) {
                let options: $options = rule.try_rule_options()?;
                $compile(&options, rule.message.clone())?;
            }
            Ok(())
        }

        pub(crate) fn check_with_files_sources_and_facts(
            root: &std::path::Path,
            config: &crate::config::v2::NoMistakesConfig,
            files: &[std::path::PathBuf],
            sources: &crate::codebase::ts_source::SourceStore,
            facts: &crate::codebase::check_facts::CheckFactMap,
        ) -> anyhow::Result<Vec<super::RuleFinding>> {
            super::catalog_rule::run_shape_allowance_rule(
                super::PreparedRuleContext::new(root, config, files, sources, facts),
                RULE_ID,
                $compile,
                $evaluate,
                |compiled| compiled.allow.usage(),
                |options| {
                    options
                        .allow
                        .iter()
                        .map(|entry| format!("column:{}", entry.column))
                        .collect()
                },
                |options| options.schema_catalog_path.as_str(),
            )
        }
    };
}
pub(crate) use column_allowance_shape_rule;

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
