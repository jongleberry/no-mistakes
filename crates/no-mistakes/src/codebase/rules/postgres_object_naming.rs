use crate::config::v2::NoMistakesConfig;
use anyhow::Result;
use no_mistakes_postgres_engine::CatalogCoverage;
use no_mistakes_postgres_rules::object_naming::{compile, evaluate, Compiled, Options};
use no_mistakes_rule_kernel::finding::RuleFinding;
use std::path::{Path, PathBuf};

pub use no_mistakes_postgres_rules::object_naming::RULE_ID;

pub(crate) fn check_with_files(
    root: &Path,
    config: &NoMistakesConfig,
    all_files: &[PathBuf],
) -> Result<Vec<RuleFinding>> {
    let sources = super::source_store_for_files(all_files);
    check_with_files_and_sources(root, config, all_files, &sources)
}

pub(crate) fn check_with_files_and_sources(
    root: &Path,
    config: &NoMistakesConfig,
    all_files: &[PathBuf],
    sources: &std::sync::Arc<crate::codebase::ts_source::SourceStore>,
) -> Result<Vec<RuleFinding>> {
    let catalog_paths =
        crate::codebase::postgres::configured_schema_catalog_paths(config, &[RULE_ID])?;
    let facts = crate::codebase::postgres::prepare_embedded_sql_facts(
        root,
        all_files,
        std::sync::Arc::clone(sources),
        Vec::new(),
        catalog_paths,
    );
    let _ = compile_applications(config)?;
    check_with_files_sources_and_facts(root, config, all_files, sources, &facts)
}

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
        findings.extend(audit.finish(
            |_| {
                options.plural_enabled()
                    && catalog.coverage() == CatalogCoverage::Complete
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
