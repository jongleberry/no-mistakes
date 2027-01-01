use super::CheckFactMap;
use std::path::PathBuf;

impl CheckFactMap {
    #[doc(hidden)]
    pub fn playwright_test_selection(
        &self,
        settings: &crate::codebase::playwright_facts::Settings,
    ) -> Option<&super::PreparedPlaywrightTests> {
        self.playwright_test_files_by_settings.get(
            &crate::codebase::check_facts::PlaywrightSettingsKey::new(settings),
        )
    }

    pub fn files(&self) -> &[PathBuf] {
        &self.files
    }

    #[cfg(any(test, feature = "test-support"))]
    #[doc(hidden)]
    pub fn graph_file_universe_is_complete(&self) -> bool {
        self.graph_files_complete
    }

    pub fn graph_file_universe(&self) -> &[PathBuf] {
        if self.graph_files_complete {
            self.graph_files.as_slice()
        } else {
            self.files.as_slice()
        }
    }

    pub fn graph_plan(&self) -> crate::codebase::ts_source::facts::TsFactPlan {
        self.graph_plan
    }

    pub fn graph_view_with_supplemental(&self, supplemental: &Self) -> Self {
        let mut graph_files = self.graph_files.clone();
        graph_files.extend(supplemental.ts.keys().cloned());
        graph_files.sort();
        graph_files.dedup();
        self.view_with_supplemental(supplemental, graph_files)
    }

    /// Add prepared facts without admitting their source paths to the primary
    /// file or graph universes.
    ///
    /// This is used for configured, out-of-scope fact consumers such as
    /// finite-set call sources. They need their facts to be addressable, but
    /// must not widen filesystem-scoped checks or canonical graph traversal.
    #[doc(hidden)]
    pub fn fact_view_with_supplemental(&self, supplemental: &Self) -> Self {
        self.view_with_supplemental(supplemental, self.graph_files.clone())
    }
    pub fn with_graph_file_universe(&self, graph_files: Vec<PathBuf>) -> Self {
        self.view_with_supplemental(&Self::default(), graph_files)
    }
}

impl CheckFactMap {
    #[doc(hidden)]
    pub fn lint_suppressions_payload(
        &self,
        path: &std::path::Path,
    ) -> Option<&(dyn std::any::Any + Send + Sync)> {
        self.ts.get(path)?.lint_suppressions.as_deref()
    }
}

impl super::CheckFileFacts {
    #[doc(hidden)]
    pub fn storybook_used_runtime_import_names(&self) -> Option<Vec<&str>> {
        self.storybook.as_ref().map(|storybook| {
            storybook
                .used_runtime_imports
                .iter()
                .map(|import| import.imported.as_str())
                .collect()
        })
    }
}
