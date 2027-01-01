use super::{
    migration, Arc, CheckFactMap, NoMistakesConfig, Path, PathBuf, Result, RuleFinding, SourceStore,
};

/// Prepare the standalone rule's schema catalog using the request's source store.
fn prepare_schema_rule_facts(
    root: &Path,
    config: &NoMistakesConfig,
    all_files: &[PathBuf],
    sources: &Arc<SourceStore>,
    rule_id: &str,
) -> Result<CheckFactMap> {
    let pg = crate::codebase::postgres_analysis::hooks();
    let catalog_paths = (pg.configured_schema_catalog_paths)(config, &[rule_id])?;
    Ok((pg.prepare_embedded_sql_facts)(
        root,
        all_files,
        Arc::clone(sources),
        Vec::new(),
        catalog_paths,
    ))
}

pub fn check_prepared_schema_rule(
    root: &Path,
    config: &NoMistakesConfig,
    all_files: &[PathBuf],
    sources: &Arc<SourceStore>,
    rule_id: &str,
    check: impl Fn(
        &Path,
        &NoMistakesConfig,
        &[PathBuf],
        &SourceStore,
        &CheckFactMap,
    ) -> Result<Vec<RuleFinding>>,
) -> Result<Vec<RuleFinding>> {
    if migration::requested(config, rule_id) {
        return migration::check(root, config, all_files, sources, rule_id, check);
    }
    let facts = prepare_schema_rule_facts(root, config, all_files, sources, rule_id)?;
    check(root, config, all_files, sources, &facts)
}
