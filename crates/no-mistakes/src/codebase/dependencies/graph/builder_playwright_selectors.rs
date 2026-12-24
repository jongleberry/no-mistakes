fn append_playwright_selector_edges(
    graph: &mut DepGraph,
    edge_inputs: &GraphEdgeBuildInputs<'_>,
    facts: Option<&dyn TsFactLookup>,
    playwright_snapshot: Option<&crate::codebase::ts_source::VisiblePathSnapshot>,
) -> Result<()> {
    if !edge_inputs.plan.playwright_selectors {
        return Ok(());
    }
    let snapshot = playwright_snapshot
        .as_ref()
        .expect("Playwright selector plan prepares a visible-path snapshot");
    let browser_setting_uses = std::sync::Mutex::new(std::mem::take(
        &mut graph.playwright_navigations.browser_setting_uses,
    ));
    let selector_edges = crate::perf_trace::trace("graph.playwright_selectors", || {
        (crate::codebase::playwright_hooks::hooks().selector_edges)(
            edge_inputs.root,
            edge_inputs.config_path,
            crate::codebase::playwright_hooks::PlaywrightSelectorEdgeInputs {
                all_files: edge_inputs.graph_files.all(),
                facts,
                partial_graph: edge_inputs.plan.route_imports.then_some(&*graph),
                catalog: edge_inputs.tsconfig_catalog,
                graph_tsconfig: Some(edge_inputs.tsconfig),
                snapshot,
                prepared_settings: edge_inputs.playwright_settings,
                interner: &edge_inputs.interner,
                browser_setting_uses: &browser_setting_uses,
            },
        )
    })?;
    graph.browser_setting_warnings =
        no_mistakes_playwright::analysis::browser_setting_warnings::one_per_config_line(
            browser_setting_uses.into_inner().unwrap_or_default(),
        );
    // Route-import selector analysis reads the partial graph, so keep
    // its historical reconstruction path. Direct selectors can append
    // to the finished index without renumbering the base graph.
    if !selector_edges.is_empty() {
        crate::perf_trace::trace("graph.playwright_selector_merge", || {
            graph.append_canonical_edges(selector_edges);
        });
    }
    Ok(())
}

impl DepGraph {
    pub fn unresolved_playwright_projects(
        &self,
    ) -> &[crate::codebase::playwright_hooks::UnresolvedPlaywrightProject] {
        &self.unresolved_playwright_projects
    }

    pub fn skipped_http_helpers(&self) -> &[(PathBuf, Vec<SkippedHttpHelperCall>)] {
        &self.skipped_http_helpers
    }

    /// Evidence that an unreadable Playwright `baseURL`/`testIdAttribute`
    /// mattered during edge construction, collected across every app.
    pub fn browser_setting_warnings(
        &self,
    ) -> &[no_mistakes_playwright::analysis::browser_setting_warnings::BrowserSettingWarning] {
        &self.browser_setting_warnings
    }

    /// What Playwright specs open, and the navigations the graph cannot link.
    pub(crate) fn playwright_navigations(
        &self,
    ) -> &crate::codebase::playwright_hooks::PlaywrightNavigations {
        &self.playwright_navigations
    }
}
