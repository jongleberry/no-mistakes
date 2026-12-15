use super::{Arc, CheckFactMap, NoMistakesConfig, Path, PathBuf, Result, RuleFinding, SourceStore};
use crate::codebase::postgres::{
    catalog_checks, has_migration_scope, CatalogCheckInputs, CatalogCheckProjection,
    CatalogCheckRequest,
};

pub(super) fn requested(config: &NoMistakesConfig, rule_id: &str) -> bool {
    crate::codebase::rules::catalog_rule::uses_migration_objects(rule_id)
        && config
            .rule_applications(rule_id)
            .iter()
            .any(|rule| has_migration_scope(config, rule))
}

pub(super) fn check(
    root: &Path,
    config: &NoMistakesConfig,
    files: &[PathBuf],
    sources: &Arc<SourceStore>,
    rule_id: &str,
    run: impl Fn(
        &Path,
        &NoMistakesConfig,
        &[PathBuf],
        &SourceStore,
        &CheckFactMap,
    ) -> Result<Vec<RuleFinding>>,
) -> Result<Vec<RuleFinding>> {
    let mut config = config.clone();
    for rule in &mut config.rules {
        rule.enabled &= rule.rule == rule_id;
    }
    let facts = super::prepare_sql_rule_facts(root, &config, files, sources, rule_id)?;
    let projected = catalog_checks(CatalogCheckInputs {
        root,
        config: &config,
        facts: &facts,
        files,
        sources,
        request: CatalogCheckRequest {
            connection_env: None,
            conflicts: None,
            treatment: None,
        },
    })?;
    if let Some(projected) = projected {
        anyhow::ensure!(
            projected.errors.is_empty(),
            "{}",
            projected.errors.join("\n")
        );
        let mut findings = run(root, &projected.config, files, sources, &projected.facts)?;
        if let Some((config, facts)) = projected.alternate {
            let alternate = run(root, &config, files, sources, &facts)?;
            CatalogCheckProjection::merge_alternate_findings(&mut findings, alternate, &config);
        }
        Ok(findings)
    } else {
        run(root, &config, files, sources, &facts)
    }
}
