use anyhow::Result;
use globset::GlobSet;
use no_mistakes_core::codebase::rules::path_filter::GlobMatcher;
use no_mistakes_core::codebase::ts_resolver::normalize_path;
use no_mistakes_core::codebase::ts_source::relative_slash_path;
use no_mistakes_core::config::v2::schema::{NoMistakesConfig, ProjectType};
use no_mistakes_core::config::v2::view::project_relative_glob;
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
                |project_root| no_mistakes_core::config::resolve(root, Path::new(project_root)),
            );
            let project_root = normalize_path(&project_root);
            let project_repo_root = project_root
                .strip_prefix(root)
                .ok()
                .map(no_mistakes_invocation::RepoPath::slash_portable_display);
            let mut route_globs = Vec::new();
            for route in &project.routes {
                let project_pattern = project_relative_glob(".", route);
                if !route_globs.contains(&project_pattern) {
                    route_globs.push(project_pattern);
                }
                if let Some(project_repo_root) = &project_repo_root {
                    let repo_pattern = project_relative_glob(project_repo_root, route);
                    if !route_globs.contains(&repo_pattern) {
                        route_globs.push(repo_pattern);
                    }
                }
            }
            projects.push(ServerRouteProject {
                name: name.clone(),
                root: project_root,
                include: GlobMatcher::new(&project.include, &format!("project `{name}` include"))?,
                exclude: GlobMatcher::new(&project.exclude, &format!("project `{name}` exclude"))?,
                routes: GlobMatcher::new(&route_globs, &format!("project `{name}` routes"))?,
            });
        }
        Ok(Self { projects })
    }

    pub(super) fn is_empty(&self) -> bool {
        self.projects.is_empty()
    }

    pub(super) fn get(&self, name: &str) -> Option<&ServerRouteProject> {
        self.projects.iter().find(|project| project.name == name)
    }

    pub(super) fn contains_project_path(&self, repo_root: &Path, path: &Path) -> bool {
        self.projects
            .iter()
            .any(|project| project.includes_path(repo_root, path))
    }

    pub(super) fn matches_seed_path(
        &self,
        repo_root: &Path,
        path: &Path,
        backend_route_seed_globset: Option<&GlobSet>,
    ) -> bool {
        self.projects.iter().any(|project| {
            project.includes_path(repo_root, path)
                && project.matches_seed(repo_root, path, backend_route_seed_globset)
        })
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
        let Some((repo_rel, project_rel)) = self.relative_paths(repo_root, path) else {
            return false;
        };
        self.routes.is_match(&repo_rel) || self.routes.is_match(&project_rel)
    }

    pub(super) fn matches_seed(
        &self,
        repo_root: &Path,
        path: &Path,
        backend_route_seed_globset: Option<&GlobSet>,
    ) -> bool {
        if self.matches_route(repo_root, path) {
            return true;
        }
        let Some(globset) = backend_route_seed_globset else {
            return false;
        };
        let Some((repo_rel, _)) = self.relative_paths(repo_root, path) else {
            return false;
        };
        globset.is_match(Path::new(&repo_rel))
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
