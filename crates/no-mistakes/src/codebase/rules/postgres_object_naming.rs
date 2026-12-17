use crate::config::v2::NoMistakesConfig;
use anyhow::Result;
use no_mistakes_postgres_rules::object_naming::{compile, evaluate, Compiled, Options};
use no_mistakes_rule_kernel::finding::RuleFinding;
use std::path::{Path, PathBuf};

pub use no_mistakes_postgres_rules::object_naming::RULE_ID;

super::prepared_rule_entrypoints!(super::check_prepared_schema_rule, compile_applications);

pub(crate) fn check_with_files_sources_and_facts(
    root: &Path,
    config: &NoMistakesConfig,
    _all_files: &[PathBuf],
    sources: &crate::codebase::ts_source::SourceStore,
    facts: &crate::codebase::check_facts::CheckFactMap,
) -> Result<Vec<RuleFinding>> {
    let mut findings = Vec::new();
    for rule in config.rule_applications(RULE_ID) {
        let options: Options = rule.try_rule_options()?;
        let compiled = compile(&options, rule.message.clone())?;
        let catalog_path = options.schema_catalog_path();
        let ignore_patterns = options.plural_ignore_patterns();
        let filter = super::path_filter::RulePathFilter::new(root, config, rule)?;
        if !facts.catalog_matches_path(catalog_path, |path| filter.is_match(path)) {
            continue;
        }
        let catalog = facts.postgres_schema_catalog(catalog_path)?;
        let audit = super::allow_audit::AllowAudit::new(
            root,
            config,
            rule,
            Some(sources),
            "plural.ignorePatterns",
            ignore_patterns.len(),
        );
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
        let path = facts.catalog_report_path(catalog_path);
        let evaluation = evaluate(catalog, &compiled, path);
        audit
            .usage
            .suppress(evaluation.used_plural_ignore_patterns.into_iter());
        findings.extend(super::catalog_rule::locate_shape_findings(
            root,
            config,
            rule,
            catalog,
            path,
            evaluation.findings,
        )?);
        findings.extend(audit.finish(
            |_| options.can_audit_plural_patterns(catalog),
            |index| ignore_patterns[index].clone(),
        ));
        findings.extend(super::catalog_rule::finish_catalog_allowance(
            &allow_audit,
            compiled.allow.usage(),
            super::catalog_rule::shape_allowance_proven(rule, catalog),
            &allow_selectors,
        ));
    }
    super::sort_findings(&mut findings);
    Ok(findings)
}

fn compile_applications(config: &NoMistakesConfig) -> Result<Vec<Compiled>> {
    config
        .rule_applications(RULE_ID)
        .into_iter()
        .map(|rule| compile(&rule.try_rule_options()?, rule.message.clone()))
        .collect()
}

#[cfg(all(test, any(nm_shard_all, nm_shard_2)))]
mod tests;
