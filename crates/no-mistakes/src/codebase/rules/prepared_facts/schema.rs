use super::{Arc, CheckFactMap, NoMistakesConfig, Path, PathBuf, Result, SourceStore};

/// Prepare the standalone rule's schema catalog using the request's source store.
pub(crate) fn prepare_schema_rule_facts(
    root: &Path,
    config: &NoMistakesConfig,
    all_files: &[PathBuf],
    sources: &Arc<SourceStore>,
    rule_id: &str,
) -> Result<CheckFactMap> {
    let catalog_paths =
        crate::codebase::postgres::configured_schema_catalog_paths(config, &[rule_id])?;
    Ok(crate::codebase::postgres::prepare_embedded_sql_facts(
        root,
        all_files,
        Arc::clone(sources),
        Vec::new(),
        catalog_paths,
    ))
}
