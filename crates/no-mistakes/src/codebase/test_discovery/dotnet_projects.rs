use crate::codebase::dotnet::{
    collect_dotnet_discovery_facts, configured_projects, project_failures, DotnetConfigProject,
    DotnetFactMap,
};
use crate::codebase::testing_analysis::discovered_tests::DiscoveryProjectWarning;
use crate::codebase::ts_resolver::normalize_path;
use crate::codebase::ts_source::{discover_files_from_visible, relative_slash_path, SourceStore};
use crate::config::resolve;
use crate::config::v2::schema::NoMistakesConfig;
use crate::integration_tests::project_config::prefix_globs;
use crate::integration_tests::types::ConfigProject;
use std::path::{Path, PathBuf};

/// Load warnings, then each failed project with its reason.
type Diagnostics = (Vec<DiscoveryProjectWarning>, Vec<(String, String)>);

pub(super) struct DotnetTargetsDiscovery {
    pub(super) projects: Vec<ConfigProject>,
    pub(super) warnings: Vec<DiscoveryProjectWarning>,
    pub(super) failed_projects: Vec<(String, String)>,
}

pub(super) fn dotnet_projects_from_visible(
    root: &Path,
    config: &NoMistakesConfig,
    visible_paths: &[PathBuf],
) -> Vec<ConfigProject> {
    dotnet_projects_and_facts_from_visible_with_sources(root, config, visible_paths, None).0
}

pub(super) fn dotnet_projects_and_facts_from_visible_with_sources(
    root: &Path,
    config: &NoMistakesConfig,
    visible_paths: &[PathBuf],
    sources: Option<&SourceStore>,
) -> (Vec<ConfigProject>, DotnetFactMap) {
    let (projects, facts, _) = collect_projects(root, config, visible_paths, sources, false);
    (projects, facts)
}

pub(super) fn dotnet_targets_discovery_with_sources(
    root: &Path,
    config: &NoMistakesConfig,
    visible_paths: &[PathBuf],
    sources: &SourceStore,
) -> DotnetTargetsDiscovery {
    let (projects, _, (warnings, failed_projects)) =
        collect_projects(root, config, visible_paths, Some(sources), true);
    DotnetTargetsDiscovery {
        projects,
        warnings,
        failed_projects,
    }
}

pub(super) fn dotnet_projects_lossy_from_visible(
    root: &Path,
    config: &NoMistakesConfig,
    visible_paths: &[PathBuf],
    sources: Option<&SourceStore>,
) -> Vec<ConfigProject> {
    collect_projects(root, config, visible_paths, sources, false).0
}

fn collect_projects(
    root: &Path,
    config: &NoMistakesConfig,
    visible_paths: &[PathBuf],
    sources: Option<&SourceStore>,
    include_diagnostics: bool,
) -> (Vec<ConfigProject>, DotnetFactMap, Diagnostics) {
    let all_files =
        discover_files_from_visible(root, &config.filesystem.skip_directories, visible_paths);
    let configured = configured_projects(root, &config.tests.dotnet);
    let facts = collect_dotnet_discovery_facts(root, &all_files, &configured, sources);
    let mut projects = Vec::new();
    for configured_project in &configured {
        let project_path = normalize_path(&resolve(root, Path::new(&configured_project.project)));
        let Some(project_facts) = facts.projects.get(&project_path) else {
            continue;
        };
        if !project_facts.is_test && !configured_project.test {
            continue;
        }
        projects.push(ConfigProject {
            config: Some(configured_project.project.clone()),
            run_config: None,
            workspace: false,
            policy_name: Some(configured_project.name.clone()),
            runner_project_arg: Some(project_facts.root_namespace.clone()),
            scope: (!configured_project.include.is_empty())
                .then(|| project_scope(root, &project_path))
                .flatten(),
            include: project_includes(root, &facts, configured_project, &project_path),
            exclude: prefix_globs(root, root, &configured_project.exclude),
            jest: None,
            directory_fallback: None,
            declared_deadlines: Default::default(),
            unproven_include: Vec::new(),
            any_folder: Default::default(),
            matcher_warnings: Vec::new(),
            vitest_conditions: Default::default(),
            runtime_aliases: Default::default(),
            unread_vitest_aliases: Vec::new(),
            additional_suites: Vec::new(),
            vitest_concurrent: false,
            playwright_storage_state: None,
            playwright_patterns: None,
            playwright_dependencies: Vec::new(),
            playwright_name_unresolved: false,
            vitest_setup: Vec::new(),
            module_name_mapper: Vec::new(),
        });
    }
    let diagnostics = sources
        .filter(|_| include_diagnostics)
        .map(|store| collect_diagnostics(root, store, &configured, &facts))
        .unwrap_or_default();
    (projects, facts, diagnostics)
}

fn collect_diagnostics(
    root: &Path,
    sources: &SourceStore,
    configured: &[DotnetConfigProject],
    facts: &DotnetFactMap,
) -> Diagnostics {
    let failures = project_failures(
        root,
        sources.msbuild_errors(),
        &[],
        |path| facts.projects.contains_key(path) || facts.failed_projects.contains(path),
        "dotnet",
    );
    let warnings: Vec<DiscoveryProjectWarning> = failures
        .iter()
        .map(|failure| DiscoveryProjectWarning {
            r#type: "dotnet-msbuild-fallback".into(),
            file: failure.file.as_deref().map_or_else(
                || ".".into(),
                no_mistakes_invocation::RepoPath::slash_os_display,
            ),
            message: failure.message.clone(),
        })
        .collect();
    let mut failed = Vec::new();
    for configured_project in configured {
        let project_path = normalize_path(&resolve(root, Path::new(&configured_project.project)));
        let rel = relative_slash_path(root, &project_path);
        if let Some(warning) = warnings.iter().find(|w| w.file == rel) {
            failed.push((rel, warning.message.clone()));
            continue;
        }
        if let Some(project_facts) = facts.projects.get(&project_path) {
            for import_path in project_facts.import_xml_errors.keys() {
                let import_rel = relative_slash_path(root, import_path);
                if let Some(warning) = warnings.iter().find(|w| w.file == import_rel) {
                    failed.push((rel.clone(), warning.message.clone()));
                }
            }
        }
    }
    failed.sort();
    failed.dedup();
    (warnings, failed)
}

fn project_scope(root: &Path, project_path: &Path) -> Option<String> {
    project_path
        .parent()
        .map(|path| relative_slash_path(root, path))
}

fn project_includes(
    root: &Path,
    facts: &DotnetFactMap,
    project: &DotnetConfigProject,
    project_path: &PathBuf,
) -> Vec<String> {
    if !project.include.is_empty() {
        return prefix_globs(root, root, &project.include);
    }
    facts
        .files_by_project
        .get(project_path)
        .into_iter()
        .flatten()
        .chain(
            facts
                .feature_projects
                .get(project_path)
                .into_iter()
                .flat_map(|found| &found.files),
        )
        .map(|path| super::literal_path_glob(&relative_slash_path(root, path)))
        .collect()
}
