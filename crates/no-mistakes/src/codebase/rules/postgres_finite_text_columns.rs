use crate::config::v2::NoMistakesConfig;
use anyhow::Result;
use no_mistakes_postgres_rules::finite_text_columns::{compile, evaluate, Options};
use no_mistakes_rule_kernel::finding::RuleFinding;
use std::path::{Path, PathBuf};

pub use no_mistakes_postgres_rules::finite_text_columns::RULE_ID;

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
        "ignoreTablePatterns",
        |rule| {
            let options: Options = rule.try_rule_options()?;
            let compiled = compile(&options, rule.message.clone())?;
            let allow_selectors = options
                .allow_entries()
                .iter()
                .map(|entry| entry.object.clone())
                .collect::<Vec<_>>();
            let allow_audit = super::allow_audit::AllowAudit::new(
                root,
                config,
                rule,
                Some(sources),
                "allow",
                allow_selectors.len(),
            );
            let unfiltered = rule.include.is_empty() && rule.exclude.is_empty() && rule.projects.is_empty();
            Ok((
                options.schema_catalog_path().to_string(),
                (compiled, allow_audit, allow_selectors, unfiltered),
                options.ignore_table_patterns().to_vec(),
                unfiltered,
            ))
        },
        |catalog, (compiled, allow_audit, allow_selectors, unfiltered), path, usage, _unfiltered| {
            let evaluation = evaluate(catalog, compiled, path);
            usage.suppress(evaluation.used_ignore_table_patterns.into_iter());
            let mut findings = evaluation.findings;
            findings.extend(super::catalog_rule::finish_catalog_allowance(
                allow_audit,
                compiled.allow.usage(),
                super::catalog_rule::shape_allowance_proven_scope(catalog, *unfiltered),
                allow_selectors,
            ));
            findings
        },
    )
}

#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
mod tests;
