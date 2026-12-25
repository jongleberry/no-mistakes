use super::super::closure_edges::{
    advance_frontier, extract_resolved_targets, ClosureFiles, ClosureScope,
};
use super::super::PreparedTestPlanRequest;
use crate::codebase::check_facts::{
    collect_wave_check_file_facts, CheckFactPlan, CheckFileFacts, PlaywrightFactPlan,
};
use crate::codebase::dependencies::extract::is_indexable;
use crate::codebase::ts_source::facts::TsFileFacts;
use crate::codebase::ts_source::FileIdMap;
use crate::fx::PathSet;
use rayon::prelude::*;
use std::path::PathBuf;

/// Collect uncollected Playwright specs and their static import closure with
/// `playwright_navigation = true`, skipping already-precollected files.
/// Returns the remaining initial frontier, or the injected-dependency
/// frontier from `advance_frontier` when no other initial files remain.
pub(super) fn collect_spec_closure(
    request: &PreparedTestPlanRequest,
    wave_plan: &CheckFactPlan,
    discovery_playwright: &PlaywrightFactPlan,
    scope: &ClosureScope<'_>,
    files: &mut ClosureFiles,
    precollected: &mut FileIdMap<CheckFileFacts>,
    frontier: Vec<PathBuf>,
) -> Vec<PathBuf> {
    let (mut spec_frontier, remaining_frontier): (Vec<PathBuf>, Vec<PathBuf>) = frontier
        .into_iter()
        .partition(|path| discovery_playwright.file(path).is_some());
    let mut spec_wave_plan = wave_plan.clone();
    spec_wave_plan.graph.playwright_navigation = true;
    spec_wave_plan.graph.imports = true;
    let mut nav_seen: PathSet = spec_frontier.iter().cloned().collect();
    while !spec_frontier.is_empty() {
        let to_parse: Vec<PathBuf> = spec_frontier
            .iter()
            .filter(|path| !precollected.contains_key(path))
            .cloned()
            .collect();
        if !to_parse.is_empty() {
            precollected.extend(collect_wave_check_file_facts(
                &request.root,
                &to_parse,
                &spec_wave_plan,
                discovery_playwright,
                &request.sources,
            ));
        }
        spec_frontier = advance_navigation_frontier(
            &spec_frontier,
            |path| precollected.get(path).map(|entry| entry.ts.as_ref()),
            scope,
            files,
            &mut nav_seen,
        );
    }
    if remaining_frontier.is_empty() && !files.paths.is_empty() {
        advance_frontier(
            &[],
            |path| precollected.get(path).map(|entry| entry.ts.as_ref()),
            scope,
            files,
        )
    } else {
        remaining_frontier
    }
}

fn advance_navigation_frontier<'a>(
    frontier: &[PathBuf],
    facts_for: impl Fn(&PathBuf) -> Option<&'a TsFileFacts> + Sync,
    scope: &ClosureScope<'_>,
    files: &mut ClosureFiles,
    nav_seen: &mut PathSet,
) -> Vec<PathBuf> {
    let per_file: Vec<Vec<PathBuf>> = frontier
        .par_iter()
        .map(|path| {
            facts_for(path).map_or_else(Vec::new, |file_facts| {
                extract_resolved_targets(
                    path,
                    file_facts,
                    scope.resolver,
                    scope.workspace,
                    scope.lookup,
                    &scope.jest,
                )
            })
        })
        .collect();
    let mut next = Vec::new();
    for target in per_file.into_iter().flatten() {
        if files.included.insert(target.clone()) {
            files.paths.push(target.clone());
            files.added_count += 1;
        }
        if nav_seen.insert(target.clone())
            && is_indexable(&target)
            && (scope.explicit_set.contains(&target) || !scope.excluded_configs.contains(&target))
        {
            next.push(target);
        }
    }
    crate::codebase::ts_source::sort_os_str_paths(&mut next);
    next.dedup();
    next
}
