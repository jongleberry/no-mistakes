use crate::paths::relative_slash_path_cow;
use anyhow::Result;
use no_mistakes_invocation::platform::path::{normalize_os_path_cow, os_path_starts_with};
use no_mistakes_ts_facts::path_norm::normalize_path;
use std::path::{Path, PathBuf};

mod glob_matcher;
pub use glob_matcher::GlobMatcher;

pub struct RuleScope<'a> {
    pub id: &'a str,
    pub include: &'a [String],
    pub exclude: &'a [String],
    pub repository: bool,
    pub allow_external_projects: bool,
}

pub struct ProjectScope<'a> {
    pub name: &'a str,
    pub root: PathBuf,
    pub include: &'a [String],
    pub exclude: &'a [String],
}

pub struct RulePathFilter {
    root: PathBuf,
    repository: bool,
    allow_external_projects: bool,
    projects: Vec<ProjectPathFilter>,
    include: GlobMatcher,
    exclude: GlobMatcher,
}

struct ProjectPathFilter {
    root: PathBuf,
    include: GlobMatcher,
    exclude: GlobMatcher,
}

impl RulePathFilter {
    pub fn new<'a>(
        root: &Path,
        scope: RuleScope<'_>,
        projects: impl IntoIterator<Item = ProjectScope<'a>>,
    ) -> Result<Self> {
        Self::build(root, scope, projects, false)
    }

    pub fn with_directory_scope<'a>(
        root: &Path,
        scope: RuleScope<'_>,
        projects: impl IntoIterator<Item = ProjectScope<'a>>,
    ) -> Result<Self> {
        Self::build(root, scope, projects, true)
    }

    fn build<'a>(
        root: &Path,
        scope: RuleScope<'_>,
        projects: impl IntoIterator<Item = ProjectScope<'a>>,
        track_directories: bool,
    ) -> Result<Self> {
        let root = normalize_path(root);
        let rule = scope.id;
        let glob = |patterns, context: &str| {
            GlobMatcher::new_with_directories(patterns, context, track_directories)
        };
        let include = glob(scope.include, &format!("rule `{rule}` include"))?;
        let exclude = glob(scope.exclude, &format!("rule `{rule}` exclude"))?;
        let mut project_filters = Vec::new();
        for project in projects {
            let name = project.name;
            project_filters.push(ProjectPathFilter {
                root: normalize_path(&project.root),
                include: glob(project.include, &format!("project `{name}` include"))?,
                exclude: glob(project.exclude, &format!("project `{name}` exclude"))?,
            });
        }
        Ok(Self {
            root,
            repository: scope.repository,
            allow_external_projects: scope.allow_external_projects,
            projects: project_filters,
            include,
            exclude,
        })
    }

    pub fn is_match(&self, path: &Path) -> bool {
        let joined;
        let input = if path.is_absolute() {
            path
        } else {
            joined = self.root.join(path);
            &joined
        };
        let path = normalize_os_path_cow(input);
        let path = path.as_ref();
        if !os_path_starts_with(path, &self.root)
            && (!self.allow_external_projects
                || !self
                    .projects
                    .iter()
                    .any(|project| os_path_starts_with(path, &project.root)))
        {
            return false;
        }
        let repo_rel = relative_slash_path_cow(&self.root, path);
        if self.repository
            && os_path_starts_with(path, &self.root)
            && self.matches_rule(repo_rel.as_ref(), None)
        {
            return true;
        }
        self.projects.iter().any(|project| {
            if !os_path_starts_with(path, &project.root) {
                return false;
            }
            let project_rel = relative_slash_path_cow(&project.root, path);
            project.matches_project(repo_rel.as_ref(), project_rel.as_ref())
                && self.matches_rule(repo_rel.as_ref(), Some(project_rel.as_ref()))
        })
    }

    pub fn may_match_below(&self, directory: &Path) -> bool {
        let directory = normalize_os_path_cow(directory);
        let directory = directory.as_ref();
        if self.repository {
            if let Some(dir) = overlapping_directory(&directory, &self.root) {
                let relative = relative_slash_path_cow(&self.root, dir);
                if may_match_below(&self.include, &self.exclude, relative.as_ref(), None) {
                    return true;
                }
            }
        }
        self.projects.iter().any(|project| {
            let Some(mut dir) = overlapping_directory(&directory, &project.root) else {
                return false;
            };
            if !self.allow_external_projects {
                let Some(repo_dir) = overlapping_directory(dir, &self.root) else {
                    return false;
                };
                dir = repo_dir;
            }
            let repo_rel = relative_slash_path_cow(&self.root, dir);
            let project_rel = relative_slash_path_cow(&project.root, dir);
            may_match_below(
                &project.include,
                &project.exclude,
                repo_rel.as_ref(),
                Some(project_rel.as_ref()),
            ) && may_match_below(
                &self.include,
                &self.exclude,
                repo_rel.as_ref(),
                Some(project_rel.as_ref()),
            )
        })
    }

    fn matches_rule(&self, repo_rel: &str, project_rel: Option<&str>) -> bool {
        let include_project_rel = project_rel.is_some_and(|rel| self.include.is_match(rel));
        let exclude_project_rel = project_rel.is_some_and(|rel| self.exclude.is_match(rel));
        (self.include.is_empty() || self.include.is_match(repo_rel) || include_project_rel)
            && !self.exclude.is_match(repo_rel)
            && !exclude_project_rel
    }
}

impl ProjectPathFilter {
    fn matches_project(&self, repo_rel: &str, project_rel: &str) -> bool {
        (self.include.is_empty()
            || self.include.is_match(repo_rel)
            || self.include.is_match(project_rel))
            && !self.exclude.is_match(repo_rel)
            && !self.exclude.is_match(project_rel)
    }
}

fn overlapping_directory<'a>(left: &'a Path, right: &'a Path) -> Option<&'a Path> {
    if os_path_starts_with(left, right) {
        Some(left)
    } else {
        os_path_starts_with(right, left).then_some(right)
    }
}

fn may_match_below(
    include: &GlobMatcher,
    exclude: &GlobMatcher,
    repo_rel: &str,
    project_rel: Option<&str>,
) -> bool {
    (include.may_match_below(repo_rel)
        || project_rel.is_some_and(|rel| include.may_match_below(rel)))
        && !exclude.excludes_subtree(repo_rel)
        && !project_rel.is_some_and(|rel| exclude.excludes_subtree(rel))
}
