//! The files each rule application reads.
use super::{validate_options, CompiledOptions, Options, RULE_ID};
use crate::codebase::dependencies::extract::is_indexable;
use crate::codebase::rules::selected_rule_files_matching_with_sources;
use crate::codebase::ts_source::{relative_slash_path, SourceStore};
use crate::config::v2::{schema::RuleDef, NoMistakesConfig};
use anyhow::Result;
use std::{
    collections::BTreeSet,
    path::{Path, PathBuf},
    sync::Arc,
};

pub(super) fn selected_sql_for_rule(
    root: &Path,
    config: &NoMistakesConfig,
    rule: &RuleDef,
    compiled: &CompiledOptions,
    files: &[PathBuf],
    sources: &SourceStore,
) -> Result<Vec<PathBuf>> {
    if compiled.sql_include.is_none() {
        return Ok(Vec::new());
    }
    selected_rule_files_matching_with_sources(root, config, rule, files, sources, |path| {
        path.extension().is_some_and(|ext| ext == "sql")
            && compiled.matches_sql(&relative_slash_path(root, path))
    })
}

pub(super) fn selected_embedded_for_rule(
    root: &Path,
    config: &NoMistakesConfig,
    rule: &RuleDef,
    compiled: &CompiledOptions,
    files: &[PathBuf],
    sources: &SourceStore,
) -> Result<Vec<PathBuf>> {
    if !compiled.embedded.selects_executors() {
        return Ok(Vec::new());
    }
    selected_rule_files_matching_with_sources(root, config, rule, files, sources, |path| {
        is_indexable(path) && compiled.matches_embedded_path(&relative_slash_path(root, path))
    })
}

#[doc(hidden)]
pub fn required_files(
    root: &Path,
    config: &NoMistakesConfig,
    files: &[PathBuf],
    sources: &SourceStore,
) -> Result<Arc<BTreeSet<PathBuf>>> {
    let mut selected = BTreeSet::new();
    for rule in config.rule_applications(RULE_ID) {
        let options: Options = rule.try_rule_options()?;
        let compiled = validate_options(&options)?;
        selected.extend(selected_sql_for_rule(
            root, config, rule, &compiled, files, sources,
        )?);
    }
    Ok(Arc::new(selected))
}
