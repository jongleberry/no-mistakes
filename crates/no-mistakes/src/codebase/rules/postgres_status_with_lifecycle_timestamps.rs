use crate::config::v2::NoMistakesConfig;
use anyhow::Result;
use no_mistakes_rule_kernel::finding::RuleFinding;
use std::path::{Path, PathBuf};

pub use no_mistakes_postgres_rules::status_with_lifecycle_timestamps::{
    compile_options, evaluate, Compiled, Options, RULE_ID,
};

super::prepared_rule_entrypoints!(super::check_prepared_schema_rule, compile_applications);

pub(crate) fn check_with_files_sources_and_facts(
    root: &Path,
    config: &NoMistakesConfig,
    _files: &[PathBuf],
    sources: &crate::codebase::ts_source::SourceStore,
    facts: &crate::codebase::check_facts::CheckFactMap,
) -> Result<Vec<RuleFinding>> {
    let mut findings = Vec::new();
    for rule in config.rule_applications(RULE_ID) {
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
        let mut compiled = compile_options(&options, rule.message.clone())?;
        let filter = super::path_filter::RulePathFilter::new(root, config, rule)?;
        if !facts.catalog_matches_path(&compiled.schema_catalog_path, |path| filter.is_match(path)) {
            continue;
        }
        let catalog = facts.postgres_schema_catalog(&compiled.schema_catalog_path)?;
        compiled.schema_catalog_path = facts
            .catalog_report_path(&compiled.schema_catalog_path)
            .into();
        let mut evaluated = evaluate(&compiled, catalog);
        evaluated.extend(super::catalog_rule::finish_catalog_allowance(
            &audit,
            compiled.allow.usage(),
            super::catalog_rule::shape_allowance_proven(rule, catalog)
                && compiled.lifecycle_check_enabled(),
            &selectors,
        ));
        findings.extend(super::catalog_rule::locate_shape_findings(
            root, config, rule, catalog, &compiled.schema_catalog_path, evaluated,
        )?);
    }
    super::sort_findings(&mut findings);
    Ok(findings)
}

fn compile_applications(config: &NoMistakesConfig) -> Result<Vec<Compiled>> {
    config
        .rule_applications(RULE_ID)
        .into_iter()
        .map(|rule| compile_options(&rule.try_rule_options()?, rule.message.clone()))
        .collect()
}

#[cfg(all(test, any(nm_shard_all, nm_shard_1)))]
mod tests;
