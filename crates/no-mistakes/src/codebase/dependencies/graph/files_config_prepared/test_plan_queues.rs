impl PreparedGraphConfig {
    /// Test plans keep every configured queue projection unchanged. Without
    /// project queue configuration they add only glide-mq's TypeScript and
    /// JavaScript edges when the project declares or imports that library,
    /// matching the worker-impact contract without widening BullMQ or the
    /// non-JavaScript queue projections.
    #[doc(hidden)]
    pub fn with_test_plan_queue_edges(mut self, automatic_glide_evidence: bool) -> Self {
        if let Some(options) = self.options.as_mut() {
            let plan = options.project_queues_configured || automatic_glide_evidence;
            options.plan_project_queues = plan;
            options.plan_project_queue_library = (plan && !options.project_queues_configured)
                .then_some(no_mistakes_queue_engine::extract_model::QueueLibrary::GlideMq);
            options.queue_file_scope = Default::default();
        }
        self
    }

    #[doc(hidden)]
    pub fn plans_project_queues(&self) -> bool {
        self.options
            .as_ref()
            .is_some_and(|options| options.plan_project_queues)
    }

    #[doc(hidden)]
    pub fn diff_defines_queue_sender_factory(&self) -> bool {
        self.options.as_ref().is_some_and(|options| {
            options
                .queue_diff_facts
                .values()
                .any(|facts| facts.defines_sender_factory())
        })
    }

    /// Removed-side queue facts reconstructed from the request's unified diffs.
    /// Test planning uses them to retain enqueue tests for worker dispatch that
    /// no longer exists in the checkout.
    #[doc(hidden)]
    pub fn set_queue_diff_facts(
        &mut self,
        facts: HashMap<PathBuf, no_mistakes_queue_engine::extract::FileFacts>,
        failures: Vec<PathBuf>,
        failed_renames: HashMap<PathBuf, PathBuf>,
    ) {
        if let Some(options) = self.options.as_mut() {
            options.queue_diff_facts = facts;
            options.queue_diff_failures = failures;
            options.queue_failed_renames = failed_renames;
        }
    }

    #[doc(hidden)]
    pub fn queue_diff_failures(&self) -> &[PathBuf] {
        self.options
            .as_ref()
            .map_or(&[], |options| options.queue_diff_failures.as_slice())
    }
}
