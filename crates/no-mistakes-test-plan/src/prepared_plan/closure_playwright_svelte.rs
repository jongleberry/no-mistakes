use super::super::closure_edges::{extract_resolved_targets, ClosureFiles, ClosureScope};
use super::super::PreparedTestPlanRequest;
use no_mistakes_core::codebase::analysis_session::AnalysisSession;
use no_mistakes_core::codebase::check_facts::CheckFileFacts;
use no_mistakes_core::codebase::ts_source::facts::{TsFactContext, TsFactPlan};
use no_mistakes_core::codebase::ts_source::FileIdMap;
use std::path::PathBuf;

pub(super) fn expand_sveltekit_components(
    request: &PreparedTestPlanRequest,
    fact_plan: TsFactPlan,
    fact_context: &TsFactContext,
    scope: &ClosureScope<'_>,
    files: &mut ClosureFiles,
    precollected: &FileIdMap<CheckFileFacts>,
    frontier: &mut Vec<PathBuf>,
) {
    let mut svelte_frontier: Vec<PathBuf> =
        no_mistakes_core::playwright::sveltekit::component_route_seeds_for_snapshot(
            &request.root,
            &files.paths,
            &request.visible_paths,
        );
    let mut svelte_seen = no_mistakes_core::fx::PathSet::default();
    while !svelte_frontier.is_empty() {
        let batch: Vec<PathBuf> = std::mem::take(&mut svelte_frontier)
            .into_iter()
            .filter(|p| svelte_seen.insert(p.clone()))
            .collect();
        if batch.is_empty() {
            break;
        }
        let session = AnalysisSession::disabled();
        let collected =
            no_mistakes_core::codebase::ts_source::facts::collect_ts_facts_with_context_sources_and_session(
                &session,
                &batch,
                fact_plan,
                fact_context,
                &request.sources,
            );
        for path in &batch {
            let Some(ts) = collected.get(path) else {
                continue;
            };
            for target in extract_resolved_targets(path, ts, scope) {
                if files.included.insert(target.clone()) {
                    files.paths.push(target.clone());
                    files.added_count += 1;
                }
                if no_mistakes_core::codebase::ts_source::is_component(&target) {
                    svelte_frontier.push(target);
                } else if !precollected.contains_key(&target) {
                    frontier.push(target);
                }
            }
        }
    }
}
