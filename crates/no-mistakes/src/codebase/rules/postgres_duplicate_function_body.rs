use crate::config::v2::NoMistakesConfig;
use anyhow::Result;
use no_mistakes_postgres_rules::duplicate_function_body::{compile, evaluate, Compiled};
use no_mistakes_rule_kernel::finding::RuleFinding;
use std::path::{Path, PathBuf};

pub use no_mistakes_postgres_rules::duplicate_function_body::RULE_ID;

super::prepared_rule_entrypoints!(super::check_prepared_schema_rule, compile_applications);

pub(crate) fn check_with_files_sources_and_facts(
    root: &Path,
    config: &NoMistakesConfig,
    _files: &[PathBuf],
    sources: &crate::codebase::ts_source::SourceStore,
    facts: &crate::codebase::check_facts::CheckFactMap,
) -> Result<Vec<RuleFinding>> {
    super::run_catalog_rule(
        root,
        config,
        facts,
        RULE_ID,
        |rule| {
            let options: no_mistakes_postgres_rules::duplicate_function_body::Options = rule.try_rule_options()?;
            let selectors = options.allow_entries().iter().map(|entry| entry.object.clone()).collect::<Vec<_>>();
            let audit = super::allow_audit::AllowAudit::new(
                root,
                config,
                rule,
                Some(sources),
                "allow",
                selectors.len(),
            );
            let unfiltered = rule.include.is_empty() && rule.exclude.is_empty() && rule.projects.is_empty();
            let compiled = compile(&options, rule.message.clone())?;
            Ok((compiled.schema_catalog_path().to_owned(), (compiled, audit, selectors, unfiltered)))
        },
        |(mut compiled, audit, selectors, unfiltered), catalog, path| {
            compiled.set_report_path(path);
            let mut findings = evaluate(catalog, &compiled);
            findings.extend(super::catalog_rule::finish_catalog_allowance(
                &audit,
                compiled.allow.usage(),
                super::catalog_rule::shape_allowance_proven_scope(catalog, unfiltered),
                &selectors,
            ));
            findings
        },
    )
}

fn compile_applications(config: &NoMistakesConfig) -> Result<Vec<Compiled>> {
    config
        .rule_applications(RULE_ID)
        .into_iter()
        .map(|rule| compile(&rule.try_rule_options()?, rule.message.clone()))
        .collect()
}
