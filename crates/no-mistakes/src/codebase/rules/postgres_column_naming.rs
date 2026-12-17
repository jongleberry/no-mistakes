use crate::config::v2::NoMistakesConfig;
use anyhow::Result;
use no_mistakes_postgres_rules::column_naming::{compile, evaluate};
use no_mistakes_rule_kernel::finding::RuleFinding;
use std::path::{Path, PathBuf};

pub use no_mistakes_postgres_rules::column_naming::{validate_options, Options, RULE_ID};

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
                .allow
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
            let exempt_selectors = compiled.require_exempt_selectors();
            let exempt_audit = super::allow_audit::AllowAudit::new(
                root,
                config,
                rule,
                Some(sources),
                "foreignKeys.requireForeignKey.exempt",
                exempt_selectors.len(),
            );
            let unfiltered = rule.include.is_empty() && rule.exclude.is_empty() && rule.projects.is_empty();
            Ok((
                options.schema_catalog_path.clone(),
                (compiled, allow_audit, allow_selectors, exempt_audit, exempt_selectors, unfiltered),
                options.ignore_table_patterns.clone(),
                unfiltered,
            ))
        },
        |catalog, (compiled, allow_audit, allow_selectors, exempt_audit, exempt_selectors, unfiltered), path, usage, _unfiltered| {
            let evaluation = evaluate(catalog, compiled, path);
            usage.suppress(evaluation.used_ignore_patterns.into_iter());
            exempt_audit
                .usage
                .suppress(evaluation.used_require_exempt.into_iter());
            let allowance_proven = super::catalog_rule::shape_allowance_proven_scope(catalog, *unfiltered)
                && catalog.first_unknown_shape_column_type().is_none();
            let mut findings = evaluation.findings;
            findings.extend(super::catalog_rule::finish_catalog_allowance(
                allow_audit,
                compiled.allow.usage(),
                allowance_proven,
                allow_selectors,
            ));
            findings.extend(exempt_audit.finish(
                |_| allowance_proven,
                |index| exempt_selectors[index].clone(),
            ));
            findings
        },
    )
}

#[cfg(all(test, any(nm_shard_all, nm_shard_1)))]
mod tests;
