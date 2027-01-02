use super::PreparedTestPlanRequest;
use no_mistakes_core::tests::Warning;

impl PreparedTestPlanRequest {
    /// Queue diagnostics only apply when this plan followed queue edges.
    pub fn queue_warnings(&self) -> Vec<Warning> {
        if !self.graph_plan.queues || !self.graph_is_initialized() {
            return Vec::new();
        }
        let mut warnings = crate::queue_globs::warnings(
            &self.root,
            &self.config,
            &self.sources,
            &self.root_visible_paths,
        );
        warnings.extend(self.prepared_graph_config.queue_diff_failures().iter().map(|path| Warning {
            r#type: "unreadable-source".into(),
            file: no_mistakes_core::codebase::ts_source::relative_slash_path(&self.root, path),
            line: None,
            message: "The plan could not fully read the removed side of the diff. Tests that enqueue jobs handled by the old worker may be missing. Provide a complete diff with readable source.".into(),
        }));
        warnings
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
