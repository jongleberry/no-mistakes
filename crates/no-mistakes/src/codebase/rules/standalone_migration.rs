use super::{path_filter::RulePathFilter, validate_options::application_errors, RuleFinding};
use crate::codebase::check_facts::{
    collect_check_facts_with_graph_files_playwright_and_sources, CheckFactMap, CheckFactPlan,
};
use crate::codebase::postgres::{
    catalog_checks, configure_catalog_supplement_plan, configure_prepared_postgres_plan,
    configured_schema_catalog_paths, has_migration_scope, is_shape_rule, CatalogCheckInputs,
};
use crate::codebase::ts_source::SourceStore;
use crate::config::v2::NoMistakesConfig;
use anyhow::Result;
use std::path::{Path, PathBuf};
use std::sync::Arc;

#[doc(hidden)]
pub fn check(
    root: &Path,
    config: &NoMistakesConfig,
    files: &[PathBuf],
    sources: &Arc<SourceStore>,
    rule_id: &str,
    evaluate: impl FnOnce(
        &Path,
        &NoMistakesConfig,
        &[PathBuf],
        &SourceStore,
        &CheckFactMap,
    ) -> Result<Vec<RuleFinding>>,
) -> Option<Result<Vec<RuleFinding>>> {
    if !is_shape_rule(rule_id)
        || !config
            .rule_applications(rule_id)
            .iter()
            .any(|rule| has_migration_scope(config, rule))
    {
        return None;
    }
    Some((|| {
        let mut config = config.clone();
        config.rules.retain(|rule| rule.rule == rule_id);
        for rule in config.rule_applications(rule_id) {
            if let Some(error) = application_errors(root, &config, rule)?.into_iter().next() {
                anyhow::bail!(error);
            }
            RulePathFilter::new(root, &config, rule)?;
        }
        let mut plan = CheckFactPlan {
            postgres_schema_catalog_paths: configured_schema_catalog_paths(&config, &[rule_id])?,
            ..Default::default()
        };
        configure_prepared_postgres_plan(root, &config, &mut plan)?;
        configure_catalog_supplement_plan(&config, &mut plan, false)?;
        let facts = collect_check_facts_with_graph_files_playwright_and_sources(
            root,
            files.to_vec(),
            Vec::new(),
            plan,
            None,
            Arc::clone(sources),
        );
        let projection = catalog_checks(CatalogCheckInputs {
            root,
            config: &config,
            facts: &facts,
            files,
            sources,
            request: Default::default(),
        })?;
        match projection {
            Some(projection) => {
                anyhow::ensure!(
                    projection.errors.is_empty(),
                    "{}",
                    projection.errors.join("\n")
                );
                evaluate(root, &projection.config, files, sources, &projection.facts)
            }
            None => evaluate(root, &config, files, sources, &facts),
        }
    })())
}
