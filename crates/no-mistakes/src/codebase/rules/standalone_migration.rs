use super::{path_filter::RulePathFilter, validate_options::application_errors, RuleFinding};
use crate::codebase::check_facts::{
    collect_check_facts_with_graph_files_playwright_and_sources, CheckFactMap, CheckFactPlan,
};
use crate::codebase::postgres_analysis::{hooks, CatalogCheckInputs};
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
    let pg = hooks();
    if !(pg.is_shape_rule)(rule_id)
        || !config
            .rule_applications(rule_id)
            .iter()
            .any(|rule| (pg.has_migration_scope)(config, rule))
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
            postgres_schema_catalog_paths: (pg.configured_schema_catalog_paths)(
                &config,
                &[rule_id],
            )?,
            ..Default::default()
        };
        (pg.configure_plan)(root, &config, &mut plan)?;
        (pg.configure_catalog_supplement)(&config, &mut plan, false)?;
        let facts = collect_check_facts_with_graph_files_playwright_and_sources(
            root,
            files.to_vec(),
            Vec::new(),
            plan,
            None,
            Arc::clone(sources),
        );
        let projection = (pg.catalog_checks)(CatalogCheckInputs {
            root,
            config: &config,
            facts: &facts,
            files,
            sources,
            request: Default::default(),
        })?;
        let (config, facts) = match &projection {
            Some(projection) => {
                anyhow::ensure!(
                    projection.errors.is_empty(),
                    "{}",
                    projection.errors.join("\n")
                );
                (&projection.config, &projection.facts)
            }
            None => (&config, &facts),
        };
        let mut findings = evaluate(root, config, files, sources, facts)?;
        let diagnostics = super::rule_set::postgres().unanalyzable_schema_diagnostics_for_rule;
        let gaps = diagnostics(root, config, files, facts, rule_id)?.findings;
        if !gaps.is_empty() {
            findings.extend(gaps);
            super::sort_findings(&mut findings);
        }
        Ok(findings)
    })())
}
