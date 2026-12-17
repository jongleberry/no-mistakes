use crate::config::v2::NoMistakesConfig;
use anyhow::Result;
use no_mistakes_postgres_rules::array_columns::{compile, evaluate_with_deferred, Options};
use no_mistakes_rule_kernel::finding::RuleFinding;
use std::path::{Path, PathBuf};

pub use no_mistakes_postgres_rules::array_columns::RULE_ID;

super::prepared_rule_entrypoints!(super::check_prepared_schema_rule);

pub(crate) fn check_with_files_sources_and_facts(
    root: &Path,
    config: &NoMistakesConfig,
    all_files: &[PathBuf],
    sources: &crate::codebase::ts_source::SourceStore,
    facts: &crate::codebase::check_facts::CheckFactMap,
) -> Result<Vec<RuleFinding>> {
    super::catalog_rule::run_audited_catalog_rule(
        super::PreparedRuleContext::new(root, config, all_files, sources, facts),
        RULE_ID,
        "allow",
        |rule| {
            let options: Options = rule.try_rule_options()?;
            let compiled = compile(&options, rule.message.clone())?;
            let selectors = options
                .allow
                .iter()
                .map(|entry| entry.object.clone())
                .collect::<Vec<_>>();
            let unfiltered = rule.include.is_empty() && rule.exclude.is_empty() && rule.projects.is_empty();
            Ok((options.schema_catalog_path, compiled, selectors, unfiltered))
        },
        |catalog, compiled, path, usage, _unfiltered| {
            let mut deferred = Default::default();
            let findings = evaluate_with_deferred(catalog, compiled, path, &mut deferred);
            facts.report_deferred_type(RULE_ID, catalog, deferred);
            compiled.allow.usage().copy_marks_into(usage);
            findings
        },
    )
}

#[cfg(all(test, any(nm_shard_all, nm_shard_2)))]
mod tests;
