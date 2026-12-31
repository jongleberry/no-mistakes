use crate::paths::relative_normalized_slash_path_cow;
use matching::{may_match_below, overlapping_directory};
use anyhow::Result;
use no_mistakes_invocation::platform::path::{
    normalize_os_path_cow, normalized_os_path_starts_with,
};
use no_mistakes_ts_facts::path_norm::normalize_path;
use std::path::{Path, PathBuf};

mod glob_matcher;
mod matching;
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
        if !normalized_os_path_starts_with(path, &self.root)
            && (!self.allow_external_projects
                || !self
                    .projects
                    .iter()
                    .any(|project| normalized_os_path_starts_with(path, &project.root)))
        {
            return false;
        }
        let repo_rel = relative_normalized_slash_path_cow(&self.root, path);
        let repo_candidate = globset::Candidate::new(Path::new(repo_rel.as_ref()));
        if self.repository
            && normalized_os_path_starts_with(path, &self.root)
            && self.matches_rule(&repo_candidate, None)
        {
            return true;
        }
        self.projects.iter().any(|project| {
            if !normalized_os_path_starts_with(path, &project.root) {
                return false;
            }
            let project_rel = relative_normalized_slash_path_cow(&project.root, path);
            let project_candidate = globset::Candidate::new(Path::new(project_rel.as_ref()));
            project.matches_project(&repo_candidate, &project_candidate)
                && self.matches_rule(&repo_candidate, Some(&project_candidate))
        })
    }

    pub fn may_match_below(&self, directory: &Path) -> bool {
        let directory = normalize_os_path_cow(directory);
        let directory = directory.as_ref();
        if self.repository {
            if let Some(dir) = overlapping_directory(&directory, &self.root) {
                let relative = relative_normalized_slash_path_cow(&self.root, dir);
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
            let repo_rel = relative_normalized_slash_path_cow(&self.root, dir);
            let project_rel = relative_normalized_slash_path_cow(&project.root, dir);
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
}
