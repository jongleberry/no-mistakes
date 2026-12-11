use crate::config::v2::NoMistakesConfig;
use anyhow::Result;
use no_mistakes_postgres_engine::CatalogCoverage;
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
        let path = facts.catalog_report_path(catalog_path);
        let evaluation = evaluate(catalog, &compiled, path);
        audit
            .usage
            .suppress(evaluation.used_plural_ignore_patterns.into_iter());
        findings.extend(super::catalog_rule::locate_shape_findings(
            root, config, rule, catalog, path, evaluation.findings,
        )?);
        let coverage = if options.plural_checks_enums() {
            catalog.coverage()
        } else {
            catalog.relation_coverage()
        };
        findings.extend(audit.finish(
            |_| {
                options.plural_enabled()
                    && coverage == CatalogCoverage::Complete
                    && catalog.skipped().is_empty()
            },
            |index| ignore_patterns[index].clone(),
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
