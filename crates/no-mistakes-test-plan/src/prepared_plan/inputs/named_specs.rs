use super::{PreparedTestPlanRequest, Result};
use no_mistakes_core::tests::TestFramework;

impl PreparedTestPlanRequest {
    pub(super) fn prepare_named_specs(&mut self) -> Result<()> {
        let settings = &self.config.tests.playwright;
        if !self.graph_plan.playwright_routes
            || !settings.test_include.is_empty()
            || !settings.projects.values().any(|p| !p.include.is_empty())
        {
            return Ok(());
        }
        // Use the same policy matches and exclusions as execution targets.
        // An unresolved runner project alone is not evidence of ownership.
        let discovered = self.discover_tests(TestFramework::Playwright)?;
        let mut specs = Vec::new();
        for (path, targets) in discovered.targets_by_path {
            for name in targets.into_iter().filter_map(|t| t.project) {
                if settings
                    .projects
                    .get(&name)
                    .is_some_and(|p| !p.include.is_empty())
                {
                    specs.push((path.clone(), name));
                }
            }
        }
        self.prepared_graph_config.set_planned_specs(specs);
        Ok(())
    }
}
