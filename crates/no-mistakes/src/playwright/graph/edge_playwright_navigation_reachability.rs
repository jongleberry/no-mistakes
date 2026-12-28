use super::Navigations;
use crate::fx::{fx_map, fx_set, FxHashMap, FxHashSet};
use no_mistakes_playwright::navigation::{
    evaluate_with_bases, prepare_shared_bases, NavigationModules,
};
use rayon::prelude::*;
use std::collections::VecDeque;
use std::path::{Path, PathBuf};

/// Evaluates every spec when any navigation helper is configured. Otherwise,
/// uses static reachability to skip specs that cannot navigate.
pub(super) fn evaluate_active_specs(
    modules: &Navigations<'_>,
    specs: &[PathBuf],
) -> Vec<no_mistakes_playwright::navigation::Navigations> {
    let active_indices = crate::perf_trace::trace("playwright.navigation_reachability", || {
        specs_reaching_navigation(modules, specs)
    });
    if !active_indices.is_empty() {
        no_mistakes_ts_facts::hooks::record_work(
            "playwright.navigation_evaluated_specs",
            active_indices.len() as u64,
        );
    }
    let observer = crate::diagnostics::current();
    let active_results: Vec<_> = crate::perf_trace::trace("playwright.navigation_evaluate", || {
        let active_paths: Vec<&Path> = active_indices
            .iter()
            .map(|&idx| specs[idx].as_path())
            .collect();
        let bases = crate::diagnostics::with_observer(observer.clone(), || {
            prepare_shared_bases(&active_paths, modules)
        });
        active_indices
            .par_iter()
            .map(|&idx| {
                crate::diagnostics::with_observer(observer.clone(), || {
                    evaluate_with_bases(&specs[idx], modules, &bases)
                })
            })
            .collect()
    });
    if active_indices.len() == specs.len() {
        return active_results;
    }
    let mut evaluated: Vec<_> = (0..specs.len())
        .map(|_| no_mistakes_playwright::navigation::Navigations::default())
        .collect();
    for (idx, result) in active_indices.into_iter().zip(active_results) {
        evaluated[idx] = result;
    }
    evaluated
}

/// Returns indices of specs whose static import closure can reach a `.goto` member,
/// an unparsed file, a pre-lowered navigation line, or a computed import.
/// Returns every index when any navigation helper is configured or when
/// lowering or import facts are unavailable.
fn specs_reaching_navigation(modules: &Navigations<'_>, specs: &[PathBuf]) -> Vec<usize> {
    let required_facts = crate::codebase::ts_source::facts::TsFactPlan {
        imports: true,
        ..Default::default()
    };
    // Import facts flag .goto, but a configured helper can navigate entirely
    // inside an external package. Only reached calls count in the evaluator.
    if !modules.navigation_helpers().is_empty()
        || modules.lowering.is_none()
        || !modules.facts.covers_ts_fact_plan(required_facts)
    {
        return (0..specs.len()).collect();
    }
    let mut visited: FxHashSet<PathBuf> = fx_set();
    let mut queue: VecDeque<PathBuf> = VecDeque::new();
    let mut reverse_edges: FxHashMap<PathBuf, Vec<PathBuf>> = fx_map();
    let mut seeds: Vec<PathBuf> = Vec::new();
    for spec in specs {
        if visited.insert(spec.clone()) {
            queue.push_back(spec.clone());
        }
    }
    while let Some(file) = queue.pop_front() {
        if modules.is_unparsed(&file) {
            seeds.push(file);
            continue;
        }
        let Some(ts_facts) = modules.facts.get_ts_facts(&file) else {
            continue;
        };
        let is_hazard = ts_facts.has_goto_member
            || ts_facts
                .playwright_navigation
                .as_ref()
                .is_some_and(|nav| nav.has_goto())
            || crate::codebase::dependencies::graph::module_references(ts_facts)
                .any(|imp| imp.computed);
        if is_hazard {
            seeds.push(file.clone());
        }
        let mut seen_specifiers: FxHashSet<&str> = fx_set();
        let specifiers = crate::codebase::dependencies::graph::module_references(ts_facts)
            .filter(|imp| !imp.computed)
            .map(|imp| imp.specifier.as_str())
            .chain(ts_facts.star_reexport_specifiers.iter().map(String::as_str));
        for specifier in specifiers {
            if matches!(specifier, "@playwright/test" | "playwright/test")
                || !seen_specifiers.insert(specifier)
            {
                continue;
            }
            if let Some(target) = modules.resolve(specifier, &file) {
                reverse_edges
                    .entry(target.clone())
                    .or_default()
                    .push(file.clone());
                if visited.insert(target.clone()) {
                    queue.push_back(target);
                }
            }
        }
    }
    let mut reachable: FxHashSet<PathBuf> = fx_set();
    let mut back: VecDeque<PathBuf> = VecDeque::new();
    for seed in seeds {
        if reachable.insert(seed.clone()) {
            back.push_back(seed);
        }
    }
    while let Some(file) = back.pop_front() {
        if let Some(importers) = reverse_edges.get(&file) {
            for importer in importers {
                if reachable.insert(importer.clone()) {
                    back.push_back(importer.clone());
                }
            }
        }
    }
    specs
        .iter()
        .enumerate()
        .filter_map(|(i, spec)| reachable.contains(spec).then_some(i))
        .collect()
}

pub(super) fn resolve_relative(
    modules: &Navigations<'_>,
    spec: &super::DiscoveredTestFile,
    found: &mut no_mistakes_playwright::navigation::Navigations,
) -> std::collections::BTreeSet<String> {
    let mut urls = std::mem::take(&mut found.urls);
    for (raw, file, line) in std::mem::take(&mut found.relative) {
        if spec.contexts.iter().any(|context| {
            context.base_url.as_ref().is_none_or(|base| {
                // Origin-only projects still use the original matcher. A relative
                // URL it cannot credit must retain the unresolved plan warning.
                no_mistakes_playwright::analysis::context::RouteIndex::base_directory(base)
                    .is_none()
                    || no_mistakes_playwright::url::navigation_paths(
                        &raw,
                        std::slice::from_ref(base),
                    )
                    .is_empty()
            })
        }) {
            found.unreadable.insert((file.clone(), line));
        }
        if modules.unresolved_mount() {
            found.partial.insert((raw.clone(), file, line));
        }
        urls.insert(raw);
    }
    urls
}

impl Navigations<'_> {
    pub(super) fn unlinked_pages(&self, url: &str) -> Vec<PathBuf> {
        let routes = self.context.route_index.unlinked(url);
        let files = routes.iter().map(|route| route.route_file.as_str());
        files
            .map(|file| no_mistakes_invocation::RepoPath::resolve_os_path(self.context.root, file))
            .chain(super::super::config::possible(
                self.context.route_index,
                Some(url),
            ))
            .collect()
    }
}
