use crate::config::v2::NoMistakesConfig;
use anyhow::Result;
use no_mistakes_postgres_engine::CatalogCoverage;
use no_mistakes_postgres_rules::column_naming::{compile, evaluate};
use no_mistakes_rule_kernel::finding::RuleFinding;
use std::path::{Path, PathBuf};

pub use no_mistakes_postgres_rules::column_naming::{validate_options, Options, RULE_ID};

super::prepared_rule_entrypoints!(super::check_prepared_schema_rule);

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
        let catalog_path = &options.schema_catalog_path;
        let Some(catalog) =
            super::selected_schema_catalog(root, config, rule, facts, catalog_path)?
        else {
            continue;
        };
        let ignore_patterns = &options.ignore_table_patterns;
        let audit = super::allow_audit::AllowAudit::new(
            root,
            config,
            rule,
            Some(sources),
            "ignoreTablePatterns",
            ignore_patterns.len(),
        );
        let evaluation = evaluate(catalog, &compiled, catalog_path);
        audit
            .usage
            .suppress(evaluation.used_ignore_patterns.into_iter());
        findings.extend(evaluation.findings);
        findings.extend(audit.finish(
            |_| catalog.coverage() == CatalogCoverage::Complete,
            |index| ignore_patterns[index].clone(),
        ));
    }
    super::sort_findings(&mut findings);
    Ok(findings)
}

#[cfg(all(test, any(nm_shard_all, nm_shard_1)))]
mod tests;
