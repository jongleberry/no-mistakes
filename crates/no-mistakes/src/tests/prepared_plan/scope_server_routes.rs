// no-mistakes-disable-file test-correspondence: production module for the tests subcommand under src/tests/
use crate::codebase::rules::path_filter::GlobMatcher;
use crate::codebase::ts_resolver::normalize_path;
use crate::codebase::ts_source::relative_slash_path;
use crate::config::v2::schema::{NoMistakesConfig, ProjectType};
use crate::config::v2::view::project_relative_glob;
use anyhow::Result;
use std::path::{Path, PathBuf};

/// Server projects whose Playwright server graph starts at configured route
/// files instead of every file in the project scope.
#[derive(Default)]
pub(super) struct ServerRouteProjects {
    projects: Vec<ServerRouteProject>,
}

pub(super) struct ServerRouteProject {
    name: String,
    root: PathBuf,
    include: GlobMatcher,
    exclude: GlobMatcher,
    routes: GlobMatcher,
}

impl ServerRouteProjects {
    pub(super) fn collect(root: &Path, config: &NoMistakesConfig) -> Result<Self> {
        let mut projects = Vec::new();
        for (name, project) in &config.projects {
            if project.type_.as_ref() != Some(&ProjectType::Server) || project.routes.is_empty() {
                continue;
            }
            let project_root = project.root.as_deref().map_or_else(
                || root.to_path_buf(),
                |project_root| crate::config::resolve(root, Path::new(project_root)),
            );
            let route_globs: Vec<String> = project
                .routes
                .iter()
                .map(|route| project_relative_glob(project.root.as_deref().unwrap_or("."), route))
                .collect();
            projects.push(ServerRouteProject {
                name: name.clone(),
                root: normalize_path(&project_root),
                include: GlobMatcher::new(&project.include, &format!("project `{name}` include"))?,
                exclude: GlobMatcher::new(&project.exclude, &format!("project `{name}` exclude"))?,
                routes: GlobMatcher::new(&route_globs, &format!("project `{name}` routes"))?,
            });
        }
        Ok(Self { projects })
    }

    pub(super) fn get(&self, name: &str) -> Option<&ServerRouteProject> {
        self.projects.iter().find(|project| project.name == name)
    }

    pub(super) fn contains_project_path(&self, repo_root: &Path, path: &Path) -> bool {
        self.projects
            .iter()
            .any(|project| project.includes_path(repo_root, path))
    }
}

impl ServerRouteProject {
    pub(super) fn includes_path(&self, repo_root: &Path, path: &Path) -> bool {
        let Some((repo_rel, project_rel)) = self.relative_paths(repo_root, path) else {
            return false;
        };
        (self.include.is_empty()
            || self.include.is_match(&repo_rel)
            || self.include.is_match(&project_rel))
            && !self.exclude.is_match(&repo_rel)
            && !self.exclude.is_match(&project_rel)
    }

    pub(super) fn matches_route(&self, repo_root: &Path, path: &Path) -> bool {
        let Some((repo_rel, _)) = self.relative_paths(repo_root, path) else {
            return false;
        };
        self.routes.is_match(&repo_rel)
    }

    fn relative_paths(&self, repo_root: &Path, path: &Path) -> Option<(String, String)> {
        let path = normalize_path(path);
        if !path.starts_with(&self.root) {
            return None;
        }
        Some((
            relative_slash_path(repo_root, &path),
            relative_slash_path(&self.root, &path),
        ))
    }
}
