use super::{normalize_scope, rel_in_scope};
use crate::vitest_project_merge::AnyFolder;
use anyhow::Result;
use globset::{Glob, GlobSet, GlobSetBuilder};
use no_mistakes_impacted_checks::normalize_glob;

#[derive(Debug, Clone)]
pub struct VitestProject {
    pub name: String,
    pub explicit: bool,
    pub scope: Option<String>,
    pub include: Vec<String>,
    /// Tests that can belong to this project, although its config was not fully read.
    pub unproven_include: Vec<String>,
    /// Patterns below every folder, when the `root` of the config was not read.
    pub any_folder: AnyFolder,
    pub exclude: Vec<String>,
}

#[derive(Debug)]
pub(super) struct ProjectGlob {
    pub(super) name: String,
    pub(super) explicit: bool,
    pub(super) scope: Option<String>,
    pub(super) include: GlobSet,
    unproven: GlobSet,
    pub(super) exclude: GlobSet,
    any_folder: (GlobSet, GlobSet),
}

fn build_globset(patterns: &[String]) -> Result<GlobSet> {
    let mut builder = GlobSetBuilder::new();
    for pattern in patterns {
        builder.add(Glob::new(&normalize_glob(pattern))?);
    }
    Ok(builder.build()?)
}

pub(super) fn build_project_globs(projects: &[VitestProject]) -> Result<Vec<ProjectGlob>> {
    projects
        .iter()
        .map(|project| {
            Ok(ProjectGlob {
                name: project.name.clone(),
                explicit: project.explicit,
                scope: project.scope.clone(),
                include: build_globset(&project.include)?,
                unproven: build_globset(&project.unproven_include)?,
                exclude: build_globset(&project.exclude)?,
                any_folder: (
                    build_globset(&project.any_folder.include)?,
                    build_globset(&project.any_folder.exclude)?,
                ),
            })
        })
        .collect()
}

/// The projects that can own a test, and whether each one certainly does.
pub(super) fn matching_projects(rel: &str, projects: &[ProjectGlob]) -> Vec<(String, bool)> {
    let matches = projects
        .iter()
        .filter(|project| project.matches(rel))
        .collect::<Vec<_>>();
    let deepest_config_scope = matches
        .iter()
        .filter(|project| !project.explicit)
        .filter_map(|project| project.scope.as_deref())
        .map(scope_depth)
        .max();
    matches
        .into_iter()
        .filter(|project| {
            project.explicit
                || deepest_config_scope.is_none_or(|depth| {
                    project.scope.as_deref().map(scope_depth).unwrap_or(0) == depth
                })
        })
        .map(|project| (project.name.clone(), project.include.is_match(rel)))
        .collect()
}

/// Whether a config can own the test because its `root` can be any folder.
pub(super) fn may_be_owned(rel: &str, projects: &[ProjectGlob]) -> bool {
    projects.iter().any(|project| {
        let (include, exclude) = &project.any_folder;
        include.is_match(rel) && !exclude.is_match(rel)
    })
}

impl ProjectGlob {
    fn matches(&self, rel: &str) -> bool {
        self.scope
            .as_deref()
            .is_none_or(|scope| rel_in_scope(rel, scope))
            && (self.include.is_match(rel) || self.unproven.is_match(rel))
            && !self.exclude.is_match(rel)
    }
}

fn scope_depth(scope: &str) -> usize {
    normalize_scope(scope)
        .split('/')
        .filter(|part| !part.is_empty())
        .count()
}
