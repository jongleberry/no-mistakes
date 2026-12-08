// no-mistakes-disable-file test-correspondence: production module for the tests subcommand under src/tests/
use super::scope_frameworks::collect_framework_scope;
use super::scope_projects::collect_project_seeds;
use super::scope_runner_tests::collect_runner_tests;
use crate::codebase::dependencies::graph::PreparedGraphConfig;
use crate::codebase::test_discovery::PreparedTestProjects;
use crate::codebase::ts_resolver::{normalize_path, TsConfig};
use crate::codebase::ts_source::{
    is_under_configured_skip_directories, SourceStore, VisiblePathSnapshot,
};
use crate::config::v2::NoMistakesConfig;
use crate::fx::PathSet;
use crate::tests::changed_files::ChangedFiles;
use crate::tests::{
    PlanArgs, PlanInventory, PlanInventoryScope, PlanInventorySources, TestFramework, Warning,
};
use anyhow::Result;
use std::path::{Path, PathBuf};

pub(super) struct SeedInventory {
    pub(super) inventory: PlanInventory,
    pub(super) seed_files: Vec<PathBuf>,
    pub(super) explicit_inputs: Vec<PathBuf>,
    pub(super) warnings: Vec<Warning>,
    pub(super) needs_import_closure: bool,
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

pub(super) fn build_seed_inventory(request: SeedScopeRequest<'_>) -> Result<SeedInventory> {
    let explicit_inputs = collect_explicit_inputs(
        request.root,
        request.args,
        request.config,
        request.collected,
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
        });
    }

    let project_seeds = collect_project_seeds(
        request.root,
        request.config,
        request.config_path,
        request.sources,
        request.discovery_files,
        &mut seen,
        &mut seed_files,
    )?;
    source_counts.projects = project_seeds.added_count;

    let runner_tests = collect_runner_tests(
        request.root,
        request.args,
        request.config,
        request.tsconfig,
        request.visible_paths,
        request.root_visible_paths,
        request.prepared_test_projects,
    )?;
    source_counts.runner_tests = extend_unique(&mut seen, &mut seed_files, runner_tests);

    if matches!(request.args.framework, None | Some(TestFramework::Vitest)) {
        let setups = request
            .prepared_test_projects
            .vitest_setup_projects()
            .into_iter()
            .flat_map(|project| project.setups.into_iter().map(|(path, _)| path))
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

    let framework_scope = collect_framework_scope(&request)?;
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
    })
}

pub(super) fn collect_explicit_inputs(
    root: &Path,
    args: &PlanArgs,
    config: &NoMistakesConfig,
    collected: &ChangedFiles,
) -> Vec<PathBuf> {
    let mut paths = Vec::new();
    for path in &collected.authoritative_files {
        paths.push(normalize_path(path));
    }
    for (index, entrypoint) in args.entrypoints.iter().enumerate() {
        let structured = args
            .entrypoint_symbols
            .get(index)
            .and_then(Option::as_ref)
            .is_some();
        let file_path = if structured {
            PathBuf::from(entrypoint.trim())
        } else {
            no_mistakes::codebase::dependencies::parse_entrypoint(entrypoint.trim()).0
        };
        if !file_path.as_os_str().is_empty() {
            paths.push(normalize_path(&crate::config::resolve(root, &file_path)));
        }
    }
    paths.retain(|path| {
        path.is_file()
            && !is_under_configured_skip_directories(
                root,
                path,
                &config.filesystem.skip_directories,
            )
    });
    crate::codebase::ts_source::sort_os_str_paths(&mut paths);
    paths.dedup();
    paths
}

pub(super) fn extend_unique(
    seen: &mut PathSet,
    target: &mut Vec<PathBuf>,
    paths: impl IntoIterator<Item = PathBuf>,
) -> usize {
    let mut added = 0usize;
    for path in paths {
        if seen.insert(path.clone()) {
            target.push(path);
            added += 1;
        }
    }
    added
}
