//! Entry-point macros for registered PostgreSQL rules.

pub(crate) fn check_prepared_sql_rule(
    root: &std::path::Path,
    config: &no_mistakes_core::config::v2::NoMistakesConfig,
    all_files: &[std::path::PathBuf],
    sources: &std::sync::Arc<no_mistakes_core::codebase::ts_source::SourceStore>,
    rule_id: &str,
    check: impl Fn(
        &std::path::Path,
        &no_mistakes_core::config::v2::NoMistakesConfig,
        &[std::path::PathBuf],
        &no_mistakes_core::codebase::ts_source::SourceStore,
        &no_mistakes_core::codebase::check_facts::CheckFactMap,
    ) -> anyhow::Result<Vec<crate::RuleFinding>>,
) -> anyhow::Result<Vec<crate::RuleFinding>> {
    no_mistakes_core::codebase::rules::check_prepared_sql_rule_with_hooks(
        root,
        config,
        all_files,
        sources,
        rule_id,
        &crate::RULES,
        check,
    )
}

macro_rules! prepared_rule_entrypoints {
    ($prepare:path $(, $precheck:ident)?) => {
        pub fn check_with_files(
            root: &std::path::Path,
            config: &no_mistakes_core::config::v2::NoMistakesConfig,
            all_files: &[std::path::PathBuf],
        ) -> anyhow::Result<Vec<super::RuleFinding>> {
            super::check_with_source_store(root, config, all_files, check_with_files_and_sources)
        }

        pub(crate) fn check_with_files_and_sources(
            root: &std::path::Path,
            config: &no_mistakes_core::config::v2::NoMistakesConfig,
            all_files: &[std::path::PathBuf],
            sources: &std::sync::Arc<no_mistakes_core::codebase::ts_source::SourceStore>,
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

macro_rules! schema_rule_with_config_entries {
    () => {
        super::prepared_rule_entrypoints!(super::check_prepared_schema_rule, compile_applications);

        fn compile_applications(
            config: &no_mistakes_core::config::v2::NoMistakesConfig,
        ) -> anyhow::Result<()> {
            for rule in config.rule_applications(RULE_ID) {
                let options: Options = rule.try_rule_options()?;
                compile(&options, rule.message.clone())?;
            }
            Ok(())
        }

        pub(crate) fn check_with_files_sources_and_facts(
            root: &std::path::Path,
            config: &no_mistakes_core::config::v2::NoMistakesConfig,
            _files: &[std::path::PathBuf],
            sources: &no_mistakes_core::codebase::ts_source::SourceStore,
            facts: &no_mistakes_core::codebase::check_facts::CheckFactMap,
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
