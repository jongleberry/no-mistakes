use super::{NoMistakesConfig, PreparedTestPlanInputs, TestFramework, WorkspaceMap};
use no_mistakes::config::v2::schema::StringOrList;
use no_mistakes::integration_tests::project_config::workspace_vitest_configs;

impl PreparedTestPlanInputs {
    pub(super) fn workspace_vitest_config(
        &self,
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
        let mut config = self.config.clone();
        config.tests.vitest.configs = Some(StringOrList::Many(paths));
        Some(config)
    }
}
