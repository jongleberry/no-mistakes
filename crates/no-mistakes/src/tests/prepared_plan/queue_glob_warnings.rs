use super::PreparedTestPlanRequest;
use crate::tests::Warning;

impl PreparedTestPlanRequest {
    /// Queue globs without a file, when this plan followed queue edges.
    pub(crate) fn queue_glob_warnings(&self) -> Vec<Warning> {
        if !self.graph_plan.queues || !self.graph_is_initialized() {
            return Vec::new();
        }
        crate::tests::queue_globs::warnings(
            &self.root,
            &self.config,
            &self.sources,
            &self.root_visible_paths,
        )
    }
}
