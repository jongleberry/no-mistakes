use super::{
    candidate_files, AnalysisSession, NoMistakesConfig, RuleDef, SourceStore, VisiblePathSnapshot,
    RULE_ID,
};
use crate::codebase::ts_source::facts::{self, TsFactContext, TsFactMap, TsFactPlan};
use anyhow::Result;
use std::path::{Path, PathBuf};

#[doc(hidden)]
pub fn required_files(
    root: &Path,
    config: &NoMistakesConfig,
    files: &[PathBuf],
) -> Result<Vec<PathBuf>> {
    selected(root, config, files, None)
}

pub(super) fn selected(
    root: &Path,
    config: &NoMistakesConfig,
    files: &[PathBuf],
    snapshot: Option<&VisiblePathSnapshot>,
) -> Result<Vec<PathBuf>> {
    let mut selected = Vec::new();
    for rule in config.rule_applications(RULE_ID) {
        selected.extend(application_files(root, config, files, rule, snapshot)?);
    }
    selected.retain(|path| crate::codebase::dependencies::extract::is_indexable(path));
    selected.sort();
    selected.dedup();
    Ok(selected)
}

pub(super) fn application_files(
    root: &Path,
    config: &NoMistakesConfig,
    files: &[PathBuf],
    rule: &RuleDef,
    snapshot: Option<&VisiblePathSnapshot>,
) -> Result<Vec<PathBuf>> {
    let roots = super::super::target_roots(root, config, rule);
    let skip = super::super::skip_dir_set(config);
    let candidates = candidate_files(root, config, files, &skip, &roots, rule, snapshot);
    super::super::path_filter::filter_rule_files(root, config, rule, &candidates)
}

pub(super) fn standalone(
    root: &Path,
    files: &[PathBuf],
    sources: &SourceStore,
    session: Option<&AnalysisSession>,
) -> TsFactMap {
    let context = TsFactContext {
        root: root.to_path_buf(),
        ..Default::default()
    };
    let plan = TsFactPlan::imports();
    match session {
        Some(session) => facts::collect_ts_facts_with_context_sources_and_session(
            session, files, plan, &context, sources,
        ),
        None => facts::collect_ts_facts_with_context_and_sources(files, plan, &context, sources),
    }
}
