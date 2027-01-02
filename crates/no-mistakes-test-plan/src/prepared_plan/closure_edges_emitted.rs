use super::{ClosureFiles, ClosureScope};
use crate::prepared_plan::PreparedTestPlanRequest;
use no_mistakes_core::codebase::check_facts::PlaywrightFactPlan;
use no_mistakes_core::codebase::dependencies::extract::is_indexable;
use no_mistakes_core::codebase::dependencies::graph::GraphBuildPlan;
use no_mistakes_core::codebase::dependencies::graph::GraphFiles;
use no_mistakes_core::codebase::test_discovery::{fallback_runner_match, TestRunner};
use no_mistakes_core::codebase::ts_source::relative_slash_path;
use no_mistakes_core::fx::{fx_map, FxHashMap};
use std::path::PathBuf;

pub(in crate::prepared_plan) fn emitted_source_map(
    discovery_lookup: &GraphFiles,
) -> FxHashMap<PathBuf, Vec<PathBuf>> {
    let mut map: FxHashMap<PathBuf, Vec<PathBuf>> = fx_map();
    for (source, emitted) in discovery_lookup.emitted_pairs() {
        map.entry(emitted.clone()).or_default().push(source.clone());
    }
    map
}

pub(super) fn admit_with_emitted_sources(
    target: PathBuf,
    scope: &ClosureScope<'_>,
    files: &mut ClosureFiles,
    next: &mut Vec<PathBuf>,
) {
    let skip_frontier = scope.lookup.is_unparsed_emitted_output(&target);
    let mut push = |path: PathBuf, skip_frontier: bool| {
        if files.included.insert(path.clone()) {
            files.paths.push(path.clone());
            files.added_count += 1;
            if !skip_frontier
                && is_indexable(&path)
                && (scope.explicit_set.contains(&path) || !scope.excluded_configs.contains(&path))
            {
                next.push(path);
            }
        }
    };
    let sources = scope.emitted_sources.get(&target);
    push(target, skip_frontier);
    if let Some(sources) = sources {
        for source in sources {
            push(source.clone(), false);
        }
    }
}

pub(in crate::prepared_plan) fn build_final_graph_files_excluding(
    request: &PreparedTestPlanRequest,
    files: Vec<PathBuf>,
    extra_excluded: &[PathBuf],
) -> GraphFiles {
    let mut excluded = request.excluded_configs.clone();
    excluded.extend(extra_excluded.iter().cloned());
    let mut graph_files = GraphFiles::from_files_with_resource_candidates_excluding_indexable(
        files,
        request.resource_candidates.clone(),
        &excluded,
    );
    for path in &request.seed_inventory.explicit_inputs {
        graph_files.add_explicit_root(path);
    }
    graph_files.linked_inputs = request.linked_targets.inputs.clone();
    graph_files
}

pub(in crate::prepared_plan) fn discovery_playwright_plan(
    request: &PreparedTestPlanRequest,
) -> Result<Option<PlaywrightFactPlan>, String> {
    if !(request.graph_plan.playwright_routes
        || request.graph_plan.playwright_integration_routes
        || request.graph_plan.playwright_selectors)
    {
        return Ok(None);
    }
    let discovery_visible = request
        .visible_paths
        .with_request_paths(&request.root, &request.discovery_files);
    request.planning_playwright_facts(&discovery_visible)
}

impl PreparedTestPlanRequest {
    pub(in crate::prepared_plan) fn planning_playwright_facts(
        &self,
        visible: &no_mistakes_core::codebase::ts_source::VisiblePathSnapshot,
    ) -> Result<Option<PlaywrightFactPlan>, String> {
        let mut plan = self
            .prepared_graph_config
            .scoped_playwright_fact_plan(
                &self.root,
                &self.tsconfig,
                visible,
                Some(&self.tsconfig_catalog),
            )
            .map_err(|error| format!("{error:#}"))?;
        // Default graph matches include ordinary unit specs. Even without
        // projects, runner fallback can still select a Playwright spec.
        // Keep every support module eligible if any such spec exists.
        if let Some(plan) = &mut plan {
            plan.skip_suite_bindings = matches!(self.playwright_projects(), Some([]))
                && self
                    .prepared_test_projects
                    .unresolved_playwright_projects
                    .is_empty()
                && !plan.paths().any(|path| {
                    fallback_runner_match(
                        TestRunner::Playwright,
                        &relative_slash_path(&self.root, path),
                    )
                });
        }
        Ok(plan)
    }

    // Default spec globs also match unit tests. Keep validation and runner
    // discovery above, but avoid the Playwright pass and both edge collectors
    // when even the full set of possible imports has no frontend targets.
    pub(in crate::prepared_plan) fn graph_playwright_demand(
        &self,
        plan: Option<PlaywrightFactPlan>,
        files: &GraphFiles,
    ) -> (GraphBuildPlan, Option<PlaywrightFactPlan>) {
        let mut graph = self.graph_plan;
        if !self.seed_inventory.needs_import_closure
            && plan.as_ref().is_some_and(|plan| plan.skip_suite_bindings)
            && self.no_playwright_targets(files)
        {
            graph.playwright_routes = false;
            graph.playwright_selectors = false;
            return (graph, None);
        }
        (graph, plan)
    }

    fn no_playwright_targets(&self, files: &GraphFiles) -> bool {
        let settings = self.prepared_graph_config.playwright_settings();
        if settings.is_empty()
            || settings.iter().any(|app| {
                !app.playwright_configs.is_empty()
                    || !app.route_coverage_sources.is_empty()
                    || !app.rewrites.is_empty()
            })
        {
            return false;
        }
        let roots: Vec<_> = settings
            .iter()
            .flat_map(|app| app.selector_roots.iter().chain([&app.frontend_root]))
            .map(|path| no_mistakes_invocation::RepoPath::resolve_os_path(&self.root, path))
            .collect();
        // A later wave can admit skipped sources and virtual compiler outputs.
        // Next.js mappings can supply routes even when no pages exist.
        if roots.iter().any(|root| !root.starts_with(&self.root)) {
            return false;
        }
        !self
            .root_visible_paths
            .iter()
            .chain(files.all())
            .chain(
                files
                    .emitted_pairs()
                    .iter()
                    .flat_map(|(source, output)| [source, output]),
            )
            .any(|path| {
                no_mistakes_core::playwright::analysis::mount::is_config(path)
                    || no_mistakes_playwright::sveltekit::is_config_file(path)
                    || roots.iter().any(|root| path.starts_with(root))
            })
    }
}
