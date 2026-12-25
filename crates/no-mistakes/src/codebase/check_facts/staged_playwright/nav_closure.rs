use super::super::super::{CheckFactPlan, CheckFileFacts, PlaywrightFactPlan};
use super::super::helpers::{collect_test_partition, graph_plan, with_imports};
use super::super::partitions::FilePartitions;
use crate::codebase::dependencies::extract::is_indexable;
use crate::codebase::ts_source::FileIdMap;
use crate::fx::{fx_set, PathSet};
use rayon::prelude::*;
use std::path::{Path, PathBuf};

/// Walk the static import closure starting from collected Playwright specs and
/// parse each uncollected dependency once with `playwright_navigation = true`
/// so later graph edge building never needs a second physical parse.
pub(super) fn collect_spec_import_closure(
    session: crate::codebase::check_facts::FactRequest<'_>,
    root: &Path,
    partitions: &FilePartitions,
    plan: &CheckFactPlan,
    playwright: &PlaywrightFactPlan,
    sources: &crate::codebase::ts_source::SourceStore,
    facts: &mut FileIdMap<CheckFileFacts>,
) {
    let Some(resolution) = playwright.module_resolution() else {
        return;
    };
    let scoped_set: PathSet = partitions
        .scoped_sources
        .iter()
        .chain(&partitions.remaining_scoped)
        .cloned()
        .collect();
    let graph_set: PathSet = partitions
        .graph_sources
        .iter()
        .chain(&partitions.playwright_only_sources)
        .chain(&partitions.remaining_graph)
        .cloned()
        .collect();
    let mut scoped_nav_plan = with_imports(plan.clone());
    scoped_nav_plan.graph.playwright_navigation = true;
    scoped_nav_plan.graph.module_initialization = plan.graph.module_initialization;
    let mut graph_nav_plan = with_imports(graph_plan(plan));
    graph_nav_plan.graph.playwright_navigation = true;
    graph_nav_plan.graph.module_initialization = plan.graph.module_initialization;

    let mut frontier: Vec<PathBuf> = playwright.paths().cloned().collect();
    let mut seen: PathSet = frontier.iter().cloned().collect();
    while !frontier.is_empty() && crate::invocation::check_timeout().is_ok() {
        let per_file: Vec<Vec<PathBuf>> = frontier
            .par_iter()
            .map(|file| {
                let Some(entry) = facts.get(file) else {
                    return Vec::new();
                };
                let mut seen_specs = fx_set();
                let mut targets = Vec::new();
                let specifiers = entry
                    .ts
                    .imports
                    .iter()
                    .filter(|imp| !imp.computed)
                    .map(|imp| imp.specifier.as_str())
                    .chain(entry.ts.star_reexport_specifiers.iter().map(String::as_str));
                for specifier in specifiers {
                    if matches!(specifier, "@playwright/test" | "playwright/test")
                        || !seen_specs.insert(specifier)
                    {
                        continue;
                    }
                    if let Some(target) = resolution.support_path(specifier, file) {
                        targets.push(target);
                    }
                }
                targets
            })
            .collect();
        let mut scoped_wave = Vec::new();
        let mut graph_wave = Vec::new();
        let mut next_frontier = Vec::new();
        for target in per_file.into_iter().flatten() {
            if seen.insert(target.clone()) && is_indexable(&target) {
                next_frontier.push(target.clone());
                if !facts.contains_key(&target) {
                    if scoped_set.contains(&target) {
                        scoped_wave.push(target);
                    } else if graph_set.contains(&target) {
                        graph_wave.push(target);
                    }
                }
            }
        }
        crate::codebase::ts_source::sort_os_str_paths(&mut scoped_wave);
        scoped_wave.dedup();
        crate::codebase::ts_source::sort_os_str_paths(&mut graph_wave);
        graph_wave.dedup();
        crate::codebase::ts_source::sort_os_str_paths(&mut next_frontier);
        next_frontier.dedup();
        if !scoped_wave.is_empty() {
            collect_test_partition(
                session,
                root,
                &scoped_wave,
                scoped_nav_plan.clone(),
                playwright,
                sources,
                facts,
            );
        }
        if !graph_wave.is_empty() {
            collect_test_partition(
                session,
                root,
                &graph_wave,
                graph_nav_plan.clone(),
                playwright,
                sources,
                facts,
            );
        }
        frontier = next_frontier;
    }
}
