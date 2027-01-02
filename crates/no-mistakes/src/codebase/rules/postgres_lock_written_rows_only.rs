use crate::codebase::{
    dependencies::extract::is_indexable,
    rules::{path_filter::RulePathFilter, selected_rule_files, RuleGlobFilter},
    ts_source::relative_slash_path,
};
use crate::config::v2::{schema::RuleDef, NoMistakesConfig};
use anyhow::Result;
use serde::Deserialize;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

pub use no_mistakes_postgres_engine::lock_written_rows_only::RULE_ID;
use no_mistakes_postgres_engine::lock_written_rows_only::{embedded_checks_enabled, Mode};
#[doc(hidden)]
pub use no_mistakes_postgres_engine::lock_written_rows_only::{
    REDUNDANT_PRELOCK, SHARE_LOCK_THEN_WRITE,
};

#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct LockCatalogOptions {
    schema_catalog_path: String,
    include: Vec<String>,
    exclude: Vec<String>,
    checks: BTreeMap<String, Mode>,
}

fn selects_embedded_files(
    root: &Path,
    config: &NoMistakesConfig,
    rule: &RuleDef,
    files: &[PathBuf],
    options: &LockCatalogOptions,
) -> Result<bool> {
    let filter = RuleGlobFilter::new(RULE_ID, &options.include, &options.exclude)?;
    Ok(selected_rule_files(root, config, rule, files)?
        .iter()
        .any(|path| is_indexable(path) && filter.includes(&relative_slash_path(root, path))))
}

#[doc(hidden)]
pub fn requires_schema_catalog(
    root: &Path,
    config: &NoMistakesConfig,
    rule: &RuleDef,
    files: &[PathBuf],
) -> Result<bool> {
    let options: LockCatalogOptions = rule.try_rule_options()?;
    let path = &options.schema_catalog_path;
    Ok(!path.is_empty()
        && embedded_checks_enabled(&options.checks)
        && RulePathFilter::matches_path(root, config, rule, path)?
        && selects_embedded_files(root, config, rule, files, &options)?)
}

#[doc(hidden)]
pub fn uses_migration_evidence(
    root: &Path,
    config: &NoMistakesConfig,
    rule: &RuleDef,
    files: &[PathBuf],
) -> Result<bool> {
    let options: LockCatalogOptions = rule.try_rule_options()?;
    Ok(embedded_checks_enabled(&options.checks)
        && selects_embedded_files(root, config, rule, files, &options)?)
}
