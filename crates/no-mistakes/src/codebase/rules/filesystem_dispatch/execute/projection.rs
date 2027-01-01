use super::rules::call_site_facts;
use super::{next_config, Path, PathBuf, PreparedFilesystemRuleInputs, Result, RuleFinding};
use crate::codebase::check_facts::CheckFactMap;
use crate::codebase::postgres_analysis::{
    hooks, CatalogCheckInputs, CatalogCheckProjection, CatalogCheckRequest,
};
use crate::config::v2::NoMistakesConfig;

pub(super) fn run(
    root: &Path,
    config: &NoMistakesConfig,
    files: &[PathBuf],
    prepared: PreparedFilesystemRuleInputs<'_>,
    facts: Option<&CheckFactMap>,
) -> Result<Vec<RuleFinding>> {
    let Some(facts) = facts.filter(|facts| {
        !(hooks().has_catalog_projections)(facts)
            && call_site_facts::migration_catalog_requested(config)
    }) else {
        return next_config::run(root, config, files, prepared, facts, false);
    };
    let Some(projection) = (hooks().catalog_checks)(CatalogCheckInputs {
        root,
        config,
        files,
        facts,
        sources: &prepared.sources,
        request: CatalogCheckRequest {
            connection_env: None,
            conflicts: None,
            treatment: None,
        },
    })?
    else {
        return next_config::run(root, config, files, prepared, Some(facts), false);
    };
    anyhow::ensure!(
        projection.errors.is_empty(),
        "{}",
        projection.errors.join("\n")
    );
    let mut findings = next_config::run(
        root,
        &projection.config,
        files,
        prepared.clone(),
        Some(&projection.facts),
        false,
    )?;
    if let Some((alternate_config, alternate_facts)) = projection.alternate {
        let alternate = next_config::run(
            root,
            &alternate_config,
            files,
            prepared,
            Some(&alternate_facts),
            false,
        )?;
        CatalogCheckProjection::merge_alternate_findings(
            &mut findings,
            alternate,
            &alternate_config,
        );
        crate::codebase::rules::analysis_policy::dedup_findings(&mut findings);
    }
    Ok(findings)
}
