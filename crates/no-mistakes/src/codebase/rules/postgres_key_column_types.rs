use crate::codebase::check_facts::CheckFactMap;
use crate::codebase::ts_source::SourceStore;
use crate::config::v2::NoMistakesConfig;
use anyhow::Result;
use no_mistakes_rule_kernel::finding::RuleFinding;
use std::path::{Path, PathBuf};

pub use no_mistakes_postgres_rules::key_column_types::{
    compile, evaluate, Compiled, Options, RULE_ID,
};

super::prepared_rule_entrypoints!(super::check_prepared_schema_rule);

pub(crate) fn check_with_files_sources_and_facts(
    root: &Path,
    config: &NoMistakesConfig,
    _all_files: &[PathBuf],
    sources: &SourceStore,
    facts: &CheckFactMap,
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
        let compiled = compile(&options, rule.message.clone())?;
        let filter = super::path_filter::RulePathFilter::new(root, config, rule)?;
        if facts.catalog_matches_path(&options.schema_catalog_path, |path| filter.is_match(path)) {
            let catalog = facts.postgres_schema_catalog(&options.schema_catalog_path)?;
            let path = facts.catalog_report_path(&options.schema_catalog_path);
            let mut deferred = Default::default();
            let evaluated = no_mistakes_postgres_rules::key_column_types::evaluate_with_deferred(
                catalog,
                &compiled,
                path,
                &mut deferred,
            )?;
            facts.report_deferred_type(RULE_ID, catalog, deferred);
            let allowance_proven = super::catalog_rule::migration_object_scope_unfiltered(rule, catalog)
                && catalog.skipped().is_empty()
                && (catalog.can_audit_shape_inventory_allowances()
                    || (!compiled.allow_enum_types() && catalog.can_audit_relation_allowances()));
            let mut evaluated = evaluated;
            evaluated.extend(super::catalog_rule::finish_catalog_allowance(
                &audit,
                compiled.allow.usage(),
                allowance_proven,
                &selectors,
            ));
            findings.extend(super::catalog_rule::locate_shape_findings(
                root, config, rule, catalog, path, evaluated,
            )?);
        }
    }
    super::sort_findings(&mut findings);
    Ok(findings)
}

#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
mod tests;
