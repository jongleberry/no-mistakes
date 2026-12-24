impl SharedTraversalContext {
    /// Add the files in built-in skipped folders that analyzed files import.
    fn admit_skipped_imports(&mut self) {
        if !self.fact_plan.imports || self.graph_files.skipped_candidates().is_empty() {
            return;
        }
        let Some(mut facts) = self.facts.take() else {
            return;
        };
        let sources = self.dataset.sources_for(&self.root);
        let workspace = self.dataset.workspace();
        let admitted = self.graph_files.admit_skipped_imports(
            graph::SkippedImportProbe {
                tsconfig: &self.tsconfig,
                tsconfig_catalog: Some(&self.tsconfig_catalog),
                workspace: &workspace,
                import_resolution_cache: Some(&self.import_resolution_cache),
                session: &self.session,
            },
            &mut facts,
            |paths| {
                crate::codebase::ts_source::facts::collect_ts_facts_with_context_sources_and_session(
                    &self.session,
                    paths,
                    self.fact_plan,
                    &self.fact_context,
                    &sources,
                )
            },
        );
        self.facts = Some(facts);
        if admitted {
            self.fact_context
                .set_visible_file_set(self.graph_files.visible_path_set());
            self.graph = None;
            self.graph_ambiguities = Default::default();
        }
    }
}
