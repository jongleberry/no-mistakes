use super::projects::runner_projects_lossy_from_visible;
use super::types::TestRunner;
use super::{compile_project_filter, resolve_tsconfig_lossy, ProjectTestFilter};
use crate::codebase::playwright_facts::paths::proof_globs;
use crate::codebase::testing_analysis::integration::DirectoryFallback;
use crate::codebase::ts_resolver::{resolve_tsconfig_from_visible_and_sources, TsConfig};
use crate::codebase::ts_source::VisiblePathSnapshot;
use crate::config::v2::schema::NoMistakesConfig;
use crate::integration_tests::runner_config::with_unresolved_vitest_projects;
use globset::GlobSet;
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

pub(crate) enum Ownership {
    Confirmed,
    Possible,
    Excluded,
}

enum ProjectFiles {
    Filter {
        filter: Box<ProjectTestFilter>,
        confirmed: bool,
        proof: Option<Box<(GlobSet, GlobSet)>>,
    },
    Directory(Box<DirectoryFallback>),
}

impl NamedProjects {
    pub(crate) fn from_snapshot(
        root: &Path,
        config: &NoMistakesConfig,
        runner: TestRunner,
        snapshot: &VisiblePathSnapshot,
    ) -> Self {
        let visible = snapshot.paths_for(root);
        let sources = snapshot.source_store_for(root);
        let tsconfig =
            resolve_tsconfig_from_visible_and_sources(None, root, &visible, sources.as_ref())
                .unwrap_or_else(|_| resolve_tsconfig_lossy(root, &[]));
        crate::integration_tests::runner_config::with_request_sources(sources, || {
            Self::load(root, config, runner, &visible, &tsconfig)
        })
    }

    pub(crate) fn load(
        root: &Path,
        config: &NoMistakesConfig,
        runner: TestRunner,
        visible: &[PathBuf],
        tsconfig: &TsConfig,
    ) -> Self {
        let (projects, unresolved) = with_unresolved_vitest_projects(|| {
            runner_projects_lossy_from_visible(root, config, runner, visible, tsconfig)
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
                        // A Playwright testDir supplies a scope, including at
                        // the root. Explicit policy globs retain their own syntax.
                        proof: if runner == TestRunner::Playwright && project.scope.is_some() {
                            Some(Box::new((
                                proof_globs(&project.include).ok()?,
                                proof_globs(&project.exclude).ok()?,
                            )))
                        } else {
                            None
                        },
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
    pub(crate) fn ownership(&self, path: &Path, rel: &str) -> Ownership {
        let mut result = Ownership::Excluded;
        for (_, files) in &self.projects {
            match files {
                ProjectFiles::Directory(directory) => {
                    if directory.patterns.may_match(path) {
                        result = Ownership::Possible;
                    }
                }
                ProjectFiles::Filter {
                    filter,
                    confirmed,
                    proof,
                } => {
                    let selected = match proof {
                        Some(globs) => globs.0.is_match(rel) && !globs.1.is_match(rel),
                        None => filter.is_match(rel),
                    };
                    if selected {
                        if *confirmed || filter.matches_after_fallback(rel) {
                            return Ownership::Confirmed;
                        }
                        result = Ownership::Possible;
                    }
                }
            }
        }
        result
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
