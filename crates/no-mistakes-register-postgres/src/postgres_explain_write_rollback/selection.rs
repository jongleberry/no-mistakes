//! The files each rule application reads.
use super::{validate_options, CompiledOptions, Options, RULE_ID};
use anyhow::Result;
use no_mistakes_core::codebase::check_facts::{CheckFactMap, CheckFactPlan};
use no_mistakes_core::codebase::dependencies::extract::is_indexable;
use no_mistakes_core::codebase::rules::selected_rule_files_matching_with_sources;
use no_mistakes_core::codebase::ts_source::{relative_slash_path, SourceStore};
use no_mistakes_core::config::v2::{schema::RuleDef, NoMistakesConfig};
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

/// Facts for a caller that has not prepared them.
pub(super) fn collect_facts(
    root: &Path,
    config: &NoMistakesConfig,
    files: &[PathBuf],
    sources: &Arc<SourceStore>,
) -> Result<CheckFactMap> {
    let paths = required_files(root, config, files, sources)?;
    let mut plan = CheckFactPlan {
        postgres_explain_write_rollback_paths: paths.clone(),
        ..Default::default()
    };
    let mut scoped = config.clone();
    scoped.rules.retain(|r| r.rule == RULE_ID);
    no_mistakes_core::codebase::postgres::assign_prepared_embedded_sql_options(&scoped, &mut plan)?;
    let fact_files = if plan.embedded_sql {
        files.to_vec()
    } else {
        paths.iter().cloned().collect()
    };
    Ok(
        no_mistakes_core::codebase::check_facts::collect_check_facts_with_graph_files_playwright_and_sources(
            root,
            fact_files,
            Vec::new(),
            plan,
            None,
            Arc::clone(sources),
        ),
    )
}
