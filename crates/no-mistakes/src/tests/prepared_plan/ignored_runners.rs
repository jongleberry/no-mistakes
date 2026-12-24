use super::{test_runner, Arc, PreparedTestPlanRequest, TestFramework};
use crate::tests::configured_plan::dep_triggers::{framework_plan, ignored_runner};
use no_mistakes::codebase::test_discovery::{
    prepare_test_projects_from_visible_with_sources_and_plan, FrameworkPreparationPlan,
    PreparedTestProjectRequest, PreparedTestProjects,
};

impl PreparedTestPlanRequest {
    /// The projects that own the tests of `framework`: the plan's own, or those
    /// of a framework that the plan only names in `ignoreChangedTests`.
    pub(super) fn test_projects_for(&self, framework: TestFramework) -> &PreparedTestProjects {
        if self
            .prepared_test_projects
            .is_prepared(test_runner(framework))
        {
            return &self.prepared_test_projects;
        }
        self.ignored_test_projects
            .get_or_init(|| self.prepare_ignored_runners())
    }

    /// Kept apart from the plan's own projects, which also decide what its graph
    /// takes for a test.
    fn prepare_ignored_runners(&self) -> PreparedTestProjects {
        let ignored = self.args.framework.into_iter().flat_map(|framework| {
            let triggers = &framework_plan(&self.config, framework).full_suite_triggers;
            triggers.ignore_changed_tests.iter().copied()
        });
        prepare_test_projects_from_visible_with_sources_and_plan(
            &self.root,
            &self.config,
            &self.root_visible_paths,
            Arc::clone(&self.tsconfig_catalog),
            PreparedTestProjectRequest {
                discovery_files: &self.discovery_files,
                graph: (&[], Default::default(), Default::default()),
                sources: Arc::clone(&self.sources),
                collect_graph_facts: false,
                playwright: None,
                preparation_plan: &FrameworkPreparationPlan::for_runners(
                    ignored.map(ignored_runner),
                ),
            },
        )
    }
}
