use super::PreparedTestPlanRequest;
use no_mistakes_core::tests::Warning;

impl PreparedTestPlanRequest {
    /// Queue globs without a file, when this plan followed queue edges.
    pub fn queue_glob_warnings(&self) -> Vec<Warning> {
        if !self.graph_plan.queues || !self.graph_is_initialized() {
            return Vec::new();
        }
        no_mistakes_core::tests::queue_globs::warnings(
            &self.root,
            &self.config,
            &self.sources,
            &self.root_visible_paths,
        )
    }

    #[cfg(feature = "test-support")]
    #[doc(hidden)]
    pub fn enable_rust_test_plan_for_test(&mut self) -> (bool, bool) {
        let flags = (
            self.graph_plan.vitest_barrel_runtime,
            self.prepared_test_projects.plain_vitest_json,
        );
        self.graph_plan.rust_test_facts = true;
        self.graph_plan.rust_test_plan = true;
        flags
    }
}
