use super::projects::runner_projects_lossy_from_visible;
use super::types::TestRunner;
use super::{compile_project_filter, resolve_tsconfig_lossy, ProjectTestFilter};
use crate::codebase::testing_analysis::integration::DirectoryFallback;
use crate::config::v2::schema::NoMistakesConfig;
use std::path::{Path, PathBuf};

/// The runner projects that a rule selects by name, loaded once for all files.
pub(crate) struct NamedProjects {
    projects: Vec<(String, ProjectFiles)>,
}

enum ProjectFiles {
    Filter(ProjectTestFilter),
    Directory(Box<DirectoryFallback>),
}

impl NamedProjects {
    pub(crate) fn load(
        root: &Path,
        config: &NoMistakesConfig,
        runner: TestRunner,
        names: &[String],
        visible: &[PathBuf],
    ) -> Self {
        let tsconfig = resolve_tsconfig_lossy(root, visible);
        let projects = runner_projects_lossy_from_visible(root, config, runner, visible, &tsconfig)
            .into_iter()
            .filter_map(|project| {
                let name = project.policy_name.clone()?;
                if !names.contains(&name) {
                    return None;
                }
                let files = match &project.directory_fallback {
                    Some(directory) => ProjectFiles::Directory(directory.clone()),
                    None => ProjectFiles::Filter(compile_project_filter(&project).ok()?),
                };
                Some((name, files))
            })
            .collect();
        Self { projects }
    }

    pub(crate) fn contains(&self, name: &str) -> bool {
        self.projects.iter().any(|(project, _)| project == name)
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
        for (_, files) in &self.projects {
            let matches = match files {
                ProjectFiles::Directory(directory) => {
                    incomplete |= !directory.names_complete;
                    fallback && directory.patterns.may_match(path)
                }
                ProjectFiles::Filter(filter) => filter.is_match(rel),
            };
            if matches {
                return true;
            }
        }
        // Missing policies can contribute candidates only when the list is incomplete.
        fallback
            && (self.projects.is_empty()
                || (incomplete
                    && names.iter().any(|name| {
                        config.tests.playwright.projects.contains_key(name) && !self.contains(name)
                    })))
    }
}
