impl SharedCheckContext {
    fn fact_plan(&self) -> no_mistakes::codebase::check_facts::CheckFactPlan {
        self.plan.clone()
    }

    fn playwright_fact_plan(&self) -> Option<no_mistakes::codebase::check_facts::PlaywrightFactPlan> {
        self.playwright_fact_plan.clone()
    }

    fn playwright_report_view(
        &self,
        options: &PlaywrightOptions,
    ) -> Option<PreparedPlaywrightView> {
        if !options.playwright_config.is_empty()
            || !same_config_path(
                &self.root,
                self.config_path.as_deref(),
                options.config.as_deref().map(Path::new),
            )
        {
            return None;
        }
        let (settings, fact_plan) = self.prepared.playwright.as_ref()?.report_view(
            options.project.as_deref(),
            options.app.as_deref(),
            options.assert_unique_html_ids,
        )?;
        Some(PreparedPlaywrightView {
            settings,
            fact_plan,
        })
    }

    fn fact_files(&self) -> &[PathBuf] {
        &self.fact_files
    }

    fn supplemental_call_site_files(&self) -> &[PathBuf] {
        &self.supplemental_call_site_files
    }

    fn graph_files(&self) -> &[PathBuf] {
        &self.graph_files
    }

    fn graph_plan(&self) -> Option<no_mistakes::codebase::dependencies::graph::GraphBuildPlan> {
        self.graph_plan
    }

    fn run(
        &self,
        facts: &no_mistakes::codebase::check_facts::CheckFactMap,
        dependency_graph: Option<
            &std::sync::Arc<no_mistakes::codebase::dependencies::graph::DepGraph>,
        >,
        include_suppressed: bool,
        include_runner_config_deadlines: bool,
        include_sql_verdicts: bool,
        catalog_options: no_mistakes::check_runner::AnalysisOptions,
    ) -> Result<no_mistakes::check_runner::CheckResults> {
        use no_mistakes::check_parallel::{
            catalog_checks_requested, run_domain_checks_with_catalogs, DomainCheckInputs,
        };
        use no_mistakes::check_ratchet::{BaselineCoverage, BaselineRun};
        use no_mistakes::check_runner::{results, CheckResults};
        let session = self.session.check_report_session();
        let all_files = self
            .fact_files
            .iter()
            .chain(&self.graph_files)
            .chain(&self.supplemental_call_site_files);
        facts.register_fact_panics(&session, all_files);
        let runner_config_deadlines = include_runner_config_deadlines
            .then(|| {
                self.plan
                    .integration_runner_configs
                    .as_ref()
                    .map(|plan| plan.deadline_evidence(facts))
            })
            .flatten();
        let config = &self.prepared.config;
        let sources = self.prepared.visible_paths.source_store_for(&self.root);
        let baseline = BaselineRun::load(
            &self.root,
            &sources,
            &self.prepared.visible_paths,
            config.baseline_ratchet.as_deref(),
            no_mistakes::check_ratchet::BaselineWriteMode::ReadOnly,
        )?;
        let baseline_checks_enabled = baseline.is_some()
            && (self.queues_enabled
                || config.rules.iter().any(|rule| config.rule_configured(&rule.rule)));
        if self.fact_files.is_empty()
            && self.graph_files.is_empty()
            && !self.filesystem_rules_enabled
            && !self.playwright_rules_enabled
            && !self.graph_rules_enabled
            && !catalog_checks_requested(config, &catalog_options)
            && !config.audits_disable_directives()
            && self.disable_directives.is_empty()
            && !baseline_checks_enabled
        {
            let mut empty = CheckResults::empty_with_config(config);
            empty.include_suppressed = include_suppressed;
            empty.include_sql_verdicts = include_sql_verdicts;
            empty.runner_config_deadlines = runner_config_deadlines;
            empty.finish_baseline(baseline, BaselineCoverage::Incomplete)?;
            return Ok(empty);
        }
        let scoped_facts = self
            .graph_plan
            .map(|_| facts.with_graph_file_universe(self.graph_files.clone()));
        let verdicts = include_sql_verdicts || (no_mistakes::codebase::postgres_analysis::hooks().has_sql_advice)(config);
        let sql_checks = config.rules.iter().any(|rule| rule.rule.starts_with("postgres-"));
        let isolated_facts = (verdicts || sql_checks)
            .then(|| scoped_facts.as_ref().unwrap_or(facts).with_fresh_sql_evidence(verdicts));
        let facts = isolated_facts.as_ref().or(scoped_facts.as_ref()).unwrap_or(facts);
        let baseline_facts = baseline.as_ref().map(|_| facts.with_fresh_baseline_evidence());
        let facts = baseline_facts.as_ref().unwrap_or(facts);
        let owned_graph = dependency_graph
            .is_none()
            .then(|| build_check_graph_if_needed(self, facts, session.clone()))
            .flatten();
        let dependency_graph = dependency_graph.or(owned_graph.as_ref());
        let domain_checks = run_domain_checks_with_catalogs(DomainCheckInputs {
            session: session.clone(),
            root: &self.root,
            config_path: &self.config_path,
            tsconfig_path: &self.tsconfig_path,
            react_enabled: self.react_enabled,
            queues_enabled: self.queues_enabled,
            integration_enabled: self.plan.integration,
            unique_exports_enabled: self.unique_exports_enabled,
            filesystem_rules_enabled: self.filesystem_rules_enabled,
            discovered_files: &self.fs_files,
            facts,
            prepared_playwright: self.prepared.playwright.as_ref(),
            prepared_react: &self.prepared.react,
            prepared_graph: self.prepared_graph.as_ref(),
            dependency_graph: dependency_graph.cloned(),
            prepared_tsconfig: &self.prepared.tsconfig,
            prepared_tsconfig_catalog: &self.prepared.tsconfig_catalog,
            visible_paths: self.prepared.visible_paths.as_ref(),
            sources: std::sync::Arc::clone(&sources),
            inferred_roots: &self.prepared.inferred_roots,
            config,
            codebase_config: &self.prepared.codebase_config,
            vitest_projects: self.prepared.vitest_projects.as_ref(),
            playwright_projects: self.prepared.playwright_projects.as_ref(),
            workflow_documents: self.prepared.workflow_documents.as_deref(),
            tsconfig_gate_project_inputs: self.prepared.tsconfig_gate_project_inputs.as_ref(),
            // Hygiene and optional accounting share the same consumed directives.
            defer_suppression: include_suppressed
                || config.audits_disable_directives()
                || baseline.is_some(),
        }, &catalog_options)?;
        let completed = results::retain_domain_checks(&session, domain_checks);
        let mut results = results::finalize_domain_checks(results::FinalizeInput {
            root: &self.root,
            graph_plan: self.graph_plan,
            facts,
            runner_config_deadlines,
            config,
            disable_directives: &self.disable_directives,
            filesystem_files: &self.fs_files,
            sources: &sources,
            filesystem_rules_enabled: self.filesystem_rules_enabled,
            react_warning: None,
            discover_duration: std::time::Duration::ZERO,
            facts_duration: std::time::Duration::ZERO,
            completed,
            include_suppressed,
            unproven_member_query_sql: facts.unproven_member_query_sql(),
            sql_verdicts: facts.sql_verdicts(),
            include_sql_verdicts,
            session: session.as_ref(),
        })?;
        let mut failures = session.check_failures();
        for failure in &mut failures {
            no_mistakes::codebase::syntax_errors::shorten(&self.root, failure);
        }
        results.incomplete.extend(failures);
        results.incomplete.sort();
        results.incomplete.dedup();
        if let Some(baseline) = baseline {
            let mut coverage = baseline.coverage(
                config, &self.plan, &self.fs_files, &session, &self.disable_directives,
            )?;
            coverage.set_runner_directory_covered(session.runner_bare_required_covered());
            let live_catalog = catalog_options.connection_env.is_some();
            coverage.set_live_catalog(live_catalog);
            coverage.resolve_legacy_ownerless(
                config, facts, dependency_graph.map(std::sync::Arc::as_ref), Some(&baseline), &sources, live_catalog,
            );
            results.finish_baseline(Some(baseline), coverage)?;
        }
        results.apply_entry_messages(&self.root, config)?;
        Ok(results)
    }
}
