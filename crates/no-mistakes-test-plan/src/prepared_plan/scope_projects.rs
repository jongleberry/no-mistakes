use super::scope::extend_unique;
use super::scope_server_routes::ServerRouteProjects;
use anyhow::Result;
use globset::GlobSet;
use no_mistakes_core::codebase::rules::path_filter::GlobMatcher;
use no_mistakes_core::codebase::rules::target_roots::target_project_root;
use no_mistakes_core::codebase::ts_resolver::normalize_path;
use no_mistakes_core::codebase::ts_source::{relative_slash_path, SourceStore};
use no_mistakes_core::config::v2::NoMistakesConfig;
use no_mistakes_core::fx::PathSet;
use no_mistakes_core::tests::{PlanInventoryProject, Warning};
use std::path::{Path, PathBuf};

pub(super) struct ProjectSeedOutput {
    pub(super) projects: Vec<PlanInventoryProject>,
    pub(super) warnings: Vec<Warning>,
    pub(super) added_count: usize,
    pub(super) server_route_seeds: Vec<(String, Vec<PathBuf>)>,
}

pub(super) struct ProjectSeedScope<'a> {
    pub(super) root: &'a Path,
    pub(super) config: &'a NoMistakesConfig,
    pub(super) config_path: Option<&'a Path>,
    pub(super) sources: &'a SourceStore,
    pub(super) discovery_files: &'a [PathBuf],
}

pub(super) fn collect_project_seeds(
    scope: ProjectSeedScope<'_>,
    server_route_projects: &ServerRouteProjects,
    backend_route_seed_globset: Option<&GlobSet>,
    seen: &mut PathSet,
    seed_files: &mut Vec<PathBuf>,
) -> Result<ProjectSeedOutput> {
    let ProjectSeedScope {
        root,
        config,
        config_path,
        sources,
        discovery_files,
    } = scope;
    let mut inferred = sources.inferred_roots_for_projects(root, config.projects.values());
    let mut projects = Vec::with_capacity(config.projects.len());
    let mut warnings = Vec::new();
    for (path, error) in sources.inferred_root_errors() {
        warnings.push(Warning {
            r#type: "unreadable-source".to_string(),
            message: format!(
                "Could not read Vite config for project root inference: {error}. Fix the file's permissions or set an explicit project root."
            ),
            file: relative_slash_path(root, &path),
            line: None,
        });
    }
    let mut added_count = 0usize;
    let mut server_route_seeds = Vec::new();
    let config_file = config_path
        .map(|path| relative_slash_path(root, path))
        .unwrap_or_else(|| ".no-mistakes.yml".to_string());

    for (name, project) in &config.projects {
        let Some(raw_project_root) = target_project_root(root, project, &mut inferred) else {
            if !project.include.is_empty() {
                push_include_empty_warning(
                    &mut warnings,
                    name,
                    &project.include,
                    ".",
                    &config_file,
                );
            }
            projects.push(PlanInventoryProject {
                name: name.clone(),
                files: 0,
            });
            continue;
        };
        let project_root = normalize_path(&raw_project_root);
        let include = GlobMatcher::new(&project.include, &format!("project `{name}` include"))?;
        let exclude = GlobMatcher::new(&project.exclude, &format!("project `{name}` exclude"))?;
        let mut matched = Vec::new();
        for path in discovery_files {
            if !path.starts_with(&project_root) {
                continue;
            }
            let repo_rel = relative_slash_path(root, path);
            let project_rel = relative_slash_path(&project_root, path);
            let included =
                include.is_empty() || include.is_match(&repo_rel) || include.is_match(&project_rel);
            let excluded = !exclude.is_empty()
                && (exclude.is_match(&repo_rel) || exclude.is_match(&project_rel));
            if included && !excluded {
                matched.push(path.clone());
            }
        }
        let matched_count = matched.len();
        if !project.include.is_empty() && matched_count == 0 {
            let display_root = relative_slash_path(root, &project_root);
            let display_root = if display_root.is_empty() {
                "."
            } else {
                &display_root
            };
            push_include_empty_warning(
                &mut warnings,
                name,
                &project.include,
                display_root,
                &config_file,
            );
        }
        projects.push(PlanInventoryProject {
            name: name.clone(),
            files: matched_count,
        });
        let route_project = server_route_projects.get(name);
        let seed_paths: Vec<PathBuf> = match route_project {
            Some(route_project) => matched
                .into_iter()
                .filter(|path| route_project.matches_seed(root, path, backend_route_seed_globset))
                .collect(),
            None => matched,
        };
        if route_project.is_some() {
            server_route_seeds.push((name.clone(), seed_paths.clone()));
        }
        added_count += extend_unique(seen, seed_files, seed_paths);
    }

    Ok(ProjectSeedOutput {
        projects,
        warnings,
        added_count,
        server_route_seeds,
    })
}

fn push_include_empty_warning(
    warnings: &mut Vec<Warning>,
    name: &str,
    include: &[String],
    display_root: &str,
    config_file: &str,
) {
    warnings.push(Warning {
        r#type: "project-include-empty".to_string(),
        message: format!(
            "Project `{name}` matched no files with include {include:?} under `{display_root}`",
        ),
        file: config_file.to_string(),
        line: None,
    });
}
