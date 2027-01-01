use crate::codebase::dependencies::graph::GraphBuildPlan;
use crate::codebase::rules::path_filter::GlobMatcher;
use crate::codebase::rules::selected_rule_files_matching_with_sources;
use crate::codebase::ts_source::{relative_slash_path, SourceStore};
use crate::config::v2::NoMistakesConfig;
use anyhow::Result;
use serde::Deserialize;
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::sync::Arc;

pub const RULE_ID: &str = "postgres-explain-write-rollback";

#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct GraphPlanOptions {
    transaction_factories: Vec<serde_yaml::Value>,
    rollback_helpers: Vec<serde_yaml::Value>,
}

#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct SqlSelectionOptions {
    sql_include: Option<Vec<String>>,
    sql_exclude: Vec<String>,
}

#[doc(hidden)]
pub fn graph_plan(config: &NoMistakesConfig) -> Option<GraphBuildPlan> {
    let configured = config
        .rules
        .iter()
        .filter(|rule| rule.enabled && rule.rule == RULE_ID)
        .any(|rule| {
            let options = rule.rule_options::<GraphPlanOptions>();
            !options.transaction_factories.is_empty() || !options.rollback_helpers.is_empty()
        });
    configured.then(|| GraphBuildPlan {
        calls: true,
        imports: true,
        ..Default::default()
    })
}

#[doc(hidden)]
pub fn required_files(
    root: &Path,
    config: &NoMistakesConfig,
    files: &[PathBuf],
    sources: &SourceStore,
) -> Result<Arc<BTreeSet<PathBuf>>> {
    (super::rule_set::postgres().explain_write_rollback_required_files)(root, config, files, sources)
}

pub(super) fn fallback_required_files(
    root: &Path,
    config: &NoMistakesConfig,
    files: &[PathBuf],
    sources: &SourceStore,
) -> Result<Arc<BTreeSet<PathBuf>>> {
    let mut selected = BTreeSet::new();
    for rule in config.rule_applications(RULE_ID) {
        let options: SqlSelectionOptions = rule.try_rule_options()?;
        let Some(include) = options.sql_include else {
            continue;
        };
        let include = GlobMatcher::new(&include, &format!("{RULE_ID} sqlInclude"))?;
        let exclude = GlobMatcher::new(&options.sql_exclude, &format!("{RULE_ID} sqlExclude"))?;
        selected.extend(selected_rule_files_matching_with_sources(
            root,
            config,
            rule,
            files,
            sources,
            |path| {
                let rel = relative_slash_path(root, path);
                path.extension().is_some_and(|ext| ext == "sql")
                    && include.is_match(&rel)
                    && !exclude.is_match(&rel)
            },
        )?);
    }
    Ok(Arc::new(selected))
}
