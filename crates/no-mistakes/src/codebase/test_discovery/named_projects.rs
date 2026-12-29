mod ownership;
use super::projects;
use super::types::TestRunner;
use super::{resolve_tsconfig_lossy, ProjectTestFilter};
use crate::codebase::testing_analysis::integration::DirectoryFallback;
use crate::codebase::ts_resolver::{resolve_tsconfig_from_visible_and_sources, TsConfig};
use crate::codebase::ts_source::VisiblePathSnapshot;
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
    pub(crate) bun: Option<Arc<NamedProjects>>,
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
    ownership: ownership::Index,
}

pub(crate) enum Ownership {
    Confirmed,
    Possible,
    Excluded,
}

enum ProjectFiles {
    Filter {
        filter: Box<ProjectTestFilter>,
        explicit: bool,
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
        let selection = std::cell::RefCell::new(
            crate::codebase::testing_analysis::integration::PlaywrightSelection {
                root: root.to_owned(),
                ..Default::default()
            },
        );
        let (projects, unresolved) = with_unresolved_vitest_projects(|| {
            if runner != TestRunner::Playwright
                || !config.rule_configured(no_mistakes_testing_engine::ids::VITEST_PROJECT_MAPPING)
            {
                return projects::runner_projects_lossy_from_visible(
                    root, config, runner, visible, tsconfig,
                );
            }
            let catalog =
                crate::codebase::ts_resolver::TsConfigCatalog::forced(root, tsconfig.clone(), None);
            projects::scopes_with_policy(
                root,
                config,
                runner,
                visible,
                &catalog,
                crate::integration_tests::project_config::DirectoryPolicy::Ownership(&selection),
            )
            .unwrap_or_else(|_| {
                selection.borrow_mut().unknown = true;
                projects::explicit_policy_projects(root, config, runner)
            })
        });
        let projects = projects
            .into_iter()
            .filter_map(|project| {
                let name = project.policy_name.clone();
                let files = match &project.directory_fallback {
                    Some(directory) => ProjectFiles::Directory(directory.clone()),
                    None => ProjectFiles::Filter {
                        filter: Box::new(
                            super::filters::runner_project_filter(runner, &project).ok()?,
                        ),
                        explicit: project.scope.is_none(),
                    },
                };
                Some((name, files))
            })
            .collect();
        Self {
            projects,
            unresolved,
            ownership: ownership::Index::new(selection.into_inner(), config),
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
