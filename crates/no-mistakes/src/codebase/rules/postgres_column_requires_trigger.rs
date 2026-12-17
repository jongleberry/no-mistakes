use crate::config::v2::NoMistakesConfig;
use anyhow::Result;
use no_mistakes_rule_kernel::finding::RuleFinding;
use std::path::{Path, PathBuf};

pub use no_mistakes_postgres_rules::column_requires_trigger::{
    compile_options, evaluate, Compiled, Options, RequirementOptions, RULE_ID,
};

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
            let options: Options = rule.try_rule_options()?;
            let selectors = options
                .allow
                .iter()
                .map(|entry| entry.object.clone())
                .collect::<Vec<_>>();
            let audit = super::allow_audit::AllowAudit::new(
                root,
                config,
                rule,
                Some(sources),
                "allow",
                selectors.len(),
            );
            let unfiltered = rule.include.is_empty() && rule.exclude.is_empty() && rule.projects.is_empty();
            let compiled = compile_options(&options)?;
            Ok((
                compiled.schema_catalog_path.clone(),
                (compiled, audit, selectors, unfiltered),
            ))
        },
        |(mut compiled, audit, selectors, unfiltered), catalog, path| {
            compiled.schema_catalog_path = path.to_owned();
            let mut findings = evaluate(&compiled, catalog);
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
        .map(|rule| compile_options(&rule.try_rule_options()?))
        .collect()
}

#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
mod tests;
