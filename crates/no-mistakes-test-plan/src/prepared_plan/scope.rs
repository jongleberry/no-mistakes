use super::scope_frameworks::collect_framework_scope;
pub(super) use super::scope_inputs::collect_explicit_inputs;
use super::scope_projects::{collect_project_seeds, ProjectSeedScope};
use super::scope_server_routes::ServerRouteProjects;
use super::scope_test_inventory::runner_tests;
use crate::changed_files::ChangedFiles;
use anyhow::Result;
use no_mistakes_core::codebase::dependencies::graph::PreparedGraphConfig;
use no_mistakes_core::codebase::test_discovery::PreparedTestProjects;
use no_mistakes_core::codebase::ts_resolver::TsConfig;
use no_mistakes_core::codebase::ts_source::{
    is_under_configured_skip_directories, SourceStore, VisiblePathSnapshot,
};
use no_mistakes_core::config::v2::NoMistakesConfig;
use no_mistakes_core::fx::PathSet;
use no_mistakes_core::tests::{
    PlanArgs, PlanInventory, PlanInventoryScope, PlanInventorySources, TestFramework, Warning,
};
use std::path::{Path, PathBuf};

pub(super) struct SeedInventory {
    pub(super) inventory: PlanInventory,
    pub(super) seed_files: Vec<PathBuf>,
    pub(super) explicit_inputs: Vec<PathBuf>,
    pub(super) warnings: Vec<Warning>,
    pub(super) needs_import_closure: bool,
    pub(super) server_route_seeds: Vec<(String, Vec<PathBuf>)>,
}

pub(super) struct SeedScopeRequest<'a> {
    pub(super) root: &'a Path,
    pub(super) args: &'a PlanArgs,
    pub(super) config: &'a NoMistakesConfig,
    pub(super) config_path: Option<&'a Path>,
    pub(super) tsconfig: &'a TsConfig,
    pub(super) visible_paths: &'a VisiblePathSnapshot,
    pub(super) root_visible_paths: &'a [PathBuf],
    pub(super) sources: &'a SourceStore,
    pub(super) discovery_files: &'a [PathBuf],
    pub(super) skipped_files: usize,
    pub(super) prepared_graph_config: &'a PreparedGraphConfig,
    pub(super) prepared_test_projects: &'a PreparedTestProjects,
    pub(super) collected: &'a ChangedFiles,
}

#[path = "scope_checkout.rs"]
mod checkout;

pub(super) fn build_seed_inventory(request: SeedScopeRequest<'_>) -> Result<SeedInventory> {
    let mut result = visible_seed_inventory(&request)?;
    checkout::warn(&request, &mut result)?;
    Ok(result)
}

fn visible_seed_inventory(request: &SeedScopeRequest<'_>) -> Result<SeedInventory> {
    let server_route_projects = if request.config.projects.is_empty()
        || !matches!(request.args.framework, Some(TestFramework::Playwright))
    {
        ServerRouteProjects::default()
    } else {
        ServerRouteProjects::collect(request.root, request.config)?
    };
    let backend_route_seed_globset =
        matches!(request.args.framework, Some(TestFramework::Playwright))
            .then(|| request.prepared_graph_config.backend_route_seed_globset())
            .flatten();
    let mut explicit_inputs = collect_explicit_inputs(
        request.root,
        request.args,
        request.config,
        request.collected,
        &server_route_projects,
        backend_route_seed_globset.as_ref(),
    );
    super::scope_queue::seed_explicit_queue_route_inputs(
        &mut explicit_inputs,
        request,
        &server_route_projects,
        backend_route_seed_globset.as_ref(),
    );
    let mut seen = PathSet::default();
    let mut seed_files = Vec::new();
    let mut source_counts = PlanInventorySources::default();

    if request.config.projects.is_empty() {
        source_counts.repository = extend_unique(
            &mut seen,
            &mut seed_files,
            request.discovery_files.iter().cloned(),
        );
        if request.config.filesystem.follow_build_output
            && super::javascript_dependency_framework(request.args.framework)
        {
            source_counts.runner_tests =
                extend_unique(&mut seen, &mut seed_files, runner_tests(request)?);
        }
        source_counts.explicit_inputs =
            extend_unique(&mut seen, &mut seed_files, explicit_inputs.iter().cloned());
        return Ok(SeedInventory {
            inventory: PlanInventory {
                scope: PlanInventoryScope::Repository,
                total_files: seed_files.len(),
                skipped_files: request.skipped_files,
                sources: source_counts,
                projects: Vec::new(),
            },
            seed_files,
            explicit_inputs,
            warnings: Vec::new(),
            needs_import_closure: false,
            server_route_seeds: Vec::new(),
        });
    }

    let mut project_seeds = collect_project_seeds(
        ProjectSeedScope {
            root: request.root,
            config: request.config,
            config_path: request.config_path,
            sources: request.sources,
            discovery_files: request.discovery_files,
        },
        &server_route_projects,
        backend_route_seed_globset.as_ref(),
        &mut seen,
        &mut seed_files,
    )?;
    for (project_name, seed_paths) in &mut project_seeds.server_route_seeds {
        let route_project = server_route_projects
            .get(project_name)
            .expect("server route seed projects are collected from the same project scope");
        let mut seed_set: PathSet = seed_paths.iter().cloned().collect();
        for path in &explicit_inputs {
            if route_project.includes_path(request.root, path)
                && route_project.matches_seed(
                    request.root,
                    path,
                    backend_route_seed_globset.as_ref(),
                )
                && seed_set.insert(path.clone())
            {
                seed_paths.push(path.clone());
            }
        }
    }
    source_counts.projects = project_seeds.added_count;

    let runner_tests = runner_tests(request)?;
    source_counts.runner_tests = extend_unique(&mut seen, &mut seed_files, runner_tests);

    if matches!(
        request.args.framework,
        None | Some(
            TestFramework::Vitest
                | TestFramework::Jest
                | TestFramework::Bun
                | TestFramework::Playwright
        )
    ) {
        let requested_runner = request.args.framework.map(super::test_runner);
        let setups = request
            .prepared_test_projects
            .vitest_setup_projects()
            .into_iter()
            .filter(|project| requested_runner.is_none_or(|runner| project.runner == runner))
            .flat_map(|project| project.setups.into_iter().map(|(path, _)| path))
            .chain(super::scope_test_inventory::jest_transform_inputs(request))
            .filter(|path| {
                path.is_file()
                    && !is_under_configured_skip_directories(
                        request.root,
                        path,
                        &request.config.filesystem.skip_directories,
                    )
            });
        source_counts.runner_setups = extend_unique(&mut seen, &mut seed_files, setups);
    }

    let framework_scope = collect_framework_scope(request)?;
    source_counts.framework_scope = extend_unique(&mut seen, &mut seed_files, framework_scope);
    source_counts.explicit_inputs =
        extend_unique(&mut seen, &mut seed_files, explicit_inputs.iter().cloned());

    Ok(SeedInventory {
        inventory: PlanInventory {
            scope: PlanInventoryScope::Projects,
            total_files: seed_files.len(),
            skipped_files: request.skipped_files,
            sources: source_counts,
            projects: project_seeds.projects,
        },
        seed_files,
        explicit_inputs,
        warnings: project_seeds.warnings,
        needs_import_closure: true,
        server_route_seeds: project_seeds.server_route_seeds,
    })
}

include!("scope_extend.rs");
