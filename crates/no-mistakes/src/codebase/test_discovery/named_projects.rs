use super::projects::runner_projects_lossy_from_visible;
use super::types::TestRunner;
use super::{compile_project_filter, resolve_tsconfig_lossy, ProjectTestFilter};
use crate::codebase::testing_analysis::integration::DirectoryFallback;
use crate::config::v2::schema::NoMistakesConfig;
use crate::integration_tests::runner_config::with_unresolved_vitest_projects;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

/// The projects of each runner that a rule entry names, loaded once per request.
///
/// Equality ignores them, so two configs compare as their declared settings.
#[doc(hidden)]
#[derive(Clone, Default)]
pub struct RunnerProjects {
    pub(crate) vitest: Option<Arc<NamedProjects>>,
    pub(crate) playwright: Option<Arc<NamedProjects>>,
}

impl PartialEq for RunnerProjects {
    fn eq(&self, _: &Self) -> bool {
        true
    }
}

impl std::fmt::Debug for RunnerProjects {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str("RunnerProjects")
    }
}

/// The projects of one runner that rule entries select by name.
pub(crate) struct NamedProjects {
    projects: Vec<(Option<String>, ProjectFiles)>,
    /// Vitest configs that were not fully read, with the line of the first gap.
    unresolved: BTreeMap<PathBuf, u32>,
}

enum ProjectFiles {
    Filter {
        filter: Box<ProjectTestFilter>,
        confirmed: bool,
    },
    Directory(Box<DirectoryFallback>),
}

impl NamedProjects {
    pub(crate) fn load(
        root: &Path,
        config: &NoMistakesConfig,
        runner: TestRunner,
        visible: &[PathBuf],
    ) -> Self {
        let tsconfig = resolve_tsconfig_lossy(root, visible);
        let (projects, unresolved) = with_unresolved_vitest_projects(|| {
            runner_projects_lossy_from_visible(root, config, runner, visible, &tsconfig)
        });
        let projects = projects
            .into_iter()
            .filter_map(|project| {
                let name = project.policy_name.clone();
                let files = match &project.directory_fallback {
                    Some(directory) => ProjectFiles::Directory(directory.clone()),
                    None => ProjectFiles::Filter {
                        filter: Box::new(compile_project_filter(&project).ok()?),
                        confirmed: project.matcher_warnings.is_empty(),
                    },
                };
                Some((name, files))
            })
            .collect();
        Self {
            projects,
            unresolved,
        }
    }

    pub(crate) fn unresolved(&self) -> &BTreeMap<PathBuf, u32> {
        &self.unresolved
    }

    pub(crate) fn contains(&self, name: &str) -> bool {
        self.projects
            .iter()
            .any(|(project, _)| project.as_deref() == Some(name))
    }

    /// Unnamed projects own files too. A planning fallback alone is not proof
    /// that the runner selects a file.
    pub(crate) fn owns(&self, rel: &str) -> bool {
        self.projects.iter().any(|(_, files)| {
            matches!(files, ProjectFiles::Filter { filter, confirmed } if filter.is_match(rel) && (*confirmed || filter.matches_after_fallback(rel)))
        })
    }

    pub(crate) fn is_match(
        &self,
        config: &NoMistakesConfig,
        names: &[String],
        path: &Path,
        rel: &str,
        fallback: bool,
    ) -> bool {
        let mut incomplete = false;
        let mut selected = false;
        for (_, files) in self
            .projects
            .iter()
            .filter(|(name, _)| name.as_ref().is_some_and(|name| names.contains(name)))
        {
            selected = true;
            let matches = match files {
                ProjectFiles::Directory(directory) => {
                    incomplete |= !directory.names_complete;
                    fallback && directory.patterns.may_match(path)
                }
                ProjectFiles::Filter { filter, .. } => filter.is_match(rel),
            };
            if matches {
                return true;
            }
        }
        // Missing policies can contribute candidates only when the list is incomplete.
        fallback
            && (!selected
                || (incomplete
                    && names.iter().any(|name| {
                        config.tests.playwright.projects.contains_key(name) && !self.contains(name)
                    })))
    }
}
