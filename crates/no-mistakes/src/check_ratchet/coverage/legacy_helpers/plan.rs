use super::{is_indexable, BaselineCoverage, CandidateEntries, SqlScopes};
use crate::check_ratchet::{BaselineDocument, BaselineRun};
use crate::codebase::{
    check_facts::CheckFactPlan, dependencies::graph::GraphBuildPlan,
    rules::postgres_sql_shape_policy, ts_resolver::normalize_path,
};
use crate::config::v2::NoMistakesConfig;
use anyhow::Result;
use std::collections::BTreeMap;
use std::path::Path;

/// Declare import-graph and helper-SQL fact demand before fact collection when
/// the loaded baseline has pre-upgrade ownerless SQL advisory allowances.
pub fn prepare_legacy_ownerless_plan(
    root: &Path,
    config: &NoMistakesConfig,
    baseline: Option<&BaselineRun>,
    plan: &mut CheckFactPlan,
    graph_plan: &mut Option<GraphBuildPlan>,
    graph_requires_full_file_universe: &mut bool,
) -> Result<()> {
    let Some(document) = baseline.and_then(BaselineRun::document) else {
        return Ok(());
    };
    let BaselineCoverage::Complete { scopes, .. } = BaselineCoverage::planned(root, config, plan)?
    else {
        return Ok(());
    };
    let candidates = collect_candidates(&scopes, Some(document));
    if candidates.is_empty() {
        return Ok(());
    }
    if candidates.contains_key(postgres_sql_shape_policy::RULE_ID) {
        plan.postgres_fragments = true;
    }
    for helpers in candidates.values() {
        plan.legacy_ownerless_helper_paths
            .extend(helpers.keys().cloned());
    }
    let required = GraphBuildPlan::imports_and_workspace();
    match graph_plan {
        Some(existing) => existing.include(required),
        None => *graph_plan = Some(required),
    }
    *graph_requires_full_file_universe = true;
    Ok(())
}

pub(super) fn collect_candidates(
    scopes: &SqlScopes,
    baseline: Option<&BaselineDocument>,
) -> CandidateEntries {
    let mut candidates: CandidateEntries = BTreeMap::new();
    let Some(baseline) = baseline else {
        return candidates;
    };
    for entry in &baseline.entries {
        let Some(rule) = entry
            .analysis_profiles
            .is_empty()
            .then(|| entry.kind.strip_prefix("advisory:"))
            .flatten()
            .filter(|rule| {
                rule.starts_with("postgres-") && !scopes.embedded_options_for(rule).is_empty()
            })
        else {
            continue;
        };
        let Some(path) = scopes
            .external_tests
            .resolve(&scopes.root, &entry.kind, &entry.file)
            .filter(|path| {
                is_indexable(path) && !scopes.embedded_covers(Some(rule), path, &entry.file)
            })
        else {
            continue;
        };
        candidates
            .entry(rule.to_owned())
            .or_default()
            .entry(normalize_path(&path))
            .or_default()
            .insert(entry.fingerprint.clone());
    }
    candidates
}
