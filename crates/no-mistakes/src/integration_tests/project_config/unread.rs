use super::{load_config_projects_inner, test_config, ConfigProject, ConfigProjectInput};
use crate::integration_tests::runner_config::with_unresolved_vitest_projects;
use crate::integration_tests::types::Framework;
use anyhow::Result;

/// The projects of every listed config. A Vitest config that was not read has none.
#[derive(Default)]
pub(super) struct ListedProjects {
    projects: Vec<ConfigProject>,
    unread: Vec<ConfigProject>,
}

impl ListedProjects {
    pub(super) fn load(
        &mut self,
        input: ConfigProjectInput<'_>,
        visible_files: &crate::fx::PathSet,
        policy: super::DirectoryPolicy<'_>,
        mapped: Option<&std::path::Path>,
    ) -> Result<()> {
        let load = || load_config_projects_inner(input, Some(visible_files), policy, mapped);
        if input.framework != Framework::Vitest {
            self.projects.extend(load()?);
            return Ok(());
        }
        let (projects, unresolved) = with_unresolved_vitest_projects(load);
        let projects = projects?;
        if projects.is_empty() && unresolved.contains_key(input.path) {
            self.unread.push(test_config::vitest::unread_project(input));
        }
        self.projects.extend(projects);
        Ok(())
    }

    /// Next to a config that was read, the tests of an unread one would be lost: only
    /// without any project do the runner's default patterns select them.
    pub(super) fn finish(mut self) -> Vec<ConfigProject> {
        if !self.projects.is_empty() {
            self.projects.append(&mut self.unread);
        }
        self.projects
    }
}
