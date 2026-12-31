use super::{NoMistakesConfig, PreparedTestPlanInputs, TestFramework, WorkspaceMap};
use no_mistakes_core::config::v2::schema::StringOrList;
use no_mistakes_core::integration_tests::project_config::workspace_vitest_configs;

impl PreparedTestPlanInputs {
    pub(super) fn workspace_vitest_config(
        &mut self,
        workspace: &WorkspaceMap,
        sources: &super::SourceStore,
    ) -> Option<NoMistakesConfig> {
        let vitest = &self.config.tests.vitest;
        if !matches!(self.args.framework, None | Some(TestFramework::Vitest))
            || vitest.configs.is_some()
            || !vitest.projects.is_empty()
            || workspace.packages.is_empty()
        {
            return None;
        }
        let paths = workspace_vitest_configs(&self.root, workspace, sources.inventory());
        if paths.is_empty() {
            return None;
        }
        // Discovery borrows the inferred list, but execution later uses the
        // request config. Keep the same working directories in both views.
        let directories = &mut self.config.tests.vitest.working_directories;
        for path in &paths {
            if let Some((dir, _)) = path.rsplit_once('/') {
                directories
                    .entry(path.clone())
                    .or_insert_with(|| dir.to_owned());
            }
        }
        let mut config = self.config.clone();
        config.tests.vitest.configs = Some(StringOrList::Many(paths));
        Some(config)
    }
}
