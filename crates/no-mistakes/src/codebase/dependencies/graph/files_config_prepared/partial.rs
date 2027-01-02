impl PreparedGraphConfig {
    /// Explicit planner ownership can extend beyond the runner's testDir.
    #[doc(hidden)]
    pub fn set_planned_specs(&mut self, specs: Vec<(PathBuf, String)>) {
        if !specs.is_empty() {
            self.no_page_specs = false;
            self.navigation_closure = true;
        }
        self.planned_specs = specs;
    }

    pub fn unresolved_projects(
        &self,
    ) -> Vec<crate::codebase::playwright_hooks::UnresolvedPlaywrightProject> {
        self.unresolved_projects.lock().unwrap().iter().cloned().collect()
    }
    #[doc(hidden)]
    pub fn playwright_scope(
        &self,
    ) -> crate::codebase::playwright_hooks::PlaywrightGraphScope<'_> {
        crate::codebase::playwright_hooks::PlaywrightGraphScope {
            settings: &self.playwright_settings,
            unresolved: Some(&self.unresolved_projects),
            imports: None,
            planned_specs: &self.planned_specs,
            navigation_lowering: None,
            no_page_specs: self.no_page_specs,
            integration_routes_only: self.integration_routes_only,
        }
    }

    #[doc(hidden)]
    pub fn playwright_settings(&self) -> &[crate::codebase::playwright_facts::Settings] {
        &self.playwright_settings
    }

    pub(crate) fn navigation_closure(&self) -> bool {
        self.navigation_closure
    }

    pub(crate) fn effective_plan(&self, mut plan: GraphBuildPlan) -> GraphBuildPlan {
        if self.playwright_failed {
            plan.playwright_routes = false;
            plan.playwright_integration_routes = false;
            plan.playwright_selectors = false;
        }
        plan
    }

    #[doc(hidden)]
    pub fn playwright_fact_plan_partial(
        &mut self,
        root: &Path,
        tsconfig: &crate::codebase::ts_resolver::TsConfig,
        visible_paths: &crate::codebase::ts_source::VisiblePathSnapshot,
    ) -> (
        Option<crate::codebase::check_facts::PlaywrightFactPlan>,
        Vec<PlaywrightPreparationFailure>,
    ) {
        let prepare_playwright = crate::codebase::playwright_hooks::hooks().partial_graph_fact_plan;
        let (mut merged, failures) = prepare_playwright(
            root,
            &mut self.playwright_settings,
            visible_paths,
            std::mem::take(&mut self.playwright_preparation_failures),
        );
        if self.playwright_settings.is_empty() && !failures.is_empty() {
            self.disable_playwright();
        }
        if let Some(plan) = merged.as_mut() {
            plan.navigation_closure = self.navigation_closure;
            plan.configure_module_resolution(
                std::sync::Arc::new(tsconfig.clone()),
                std::sync::Arc::clone(&self.workspace),
                visible_paths,
                root,
            );
        }
        (merged, failures)
    }
}
