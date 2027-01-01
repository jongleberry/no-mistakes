use anyhow::Result;
use no_mistakes::codebase::check_facts::CheckFactPlan;
use no_mistakes::config::v2::NoMistakesConfig;
use std::path::{Path, PathBuf};

#[derive(Default)]
pub struct PreparedFactDemand {
    test_import_files: Vec<PathBuf>,
    pub companion_import_files: Vec<PathBuf>,
    pub has_companion_plan: bool,
    call_site_files: Vec<PathBuf>,
    comment_files: Vec<PathBuf>,
    vitest_default_exclude_files: Vec<PathBuf>,
    csp_allowed_origins_files: Vec<PathBuf>,
    dynamodb_access_safety_files: Vec<PathBuf>,
    complexity_files: Vec<PathBuf>,
    test_body_files: Vec<PathBuf>,
    nested_control_files: Vec<PathBuf>,
    shared_pending_id_files: Vec<PathBuf>,
    test_reliability_files: Vec<PathBuf>,
    postgres_explain_write_files: Vec<PathBuf>,
    runner_config_files: Vec<PathBuf>,
    needs_other_facts: bool,
}

impl PreparedFactDemand {
    pub fn include_companion_plan(&mut self, plan: &CheckFactPlan) {
        self.has_companion_plan = !plan.companion_import_plans.is_empty();
        self.companion_import_files.clear();
        // Only a companion-only primary scope consumes this membership list.
        // Other consumers already retain the complete discovered scope.
        if self.has_companion_plan && !self.needs_other_facts {
            self.companion_import_files
                .extend(plan.production_import_paths.iter().cloned());
        }
    }

    pub fn include_discovered_files(
        &mut self,
        root: &Path,
        config: &NoMistakesConfig,
        files: &[PathBuf],
        sources: &no_mistakes::codebase::ts_source::SourceStore,
        session: Option<&no_mistakes::codebase::analysis_session::AnalysisSession>,
        plan: &mut CheckFactPlan,
    ) -> Result<()> {
        use no_mistakes::codebase::rules as r;
        self.test_import_files = r::test_import_files(root, config, files)?;
        plan.imports |= !self.test_import_files.is_empty();
        r::required_companion_imports::configure_fact_plan(root, config, files, sources, plan)?;
        self.include_companion_plan(plan);
        plan.postgres_explain_write_rollback_paths =
            r::postgres_explain_write_rollback::required_files(root, config, files, sources)?;
        self.postgres_explain_write_files = plan
            .postgres_explain_write_rollback_paths
            .iter()
            .cloned()
            .collect();
        plan.vitest_default_exclude_paths =
            r::vitest_default_excludes::required_files(root, config, files)?;
        plan.csp_allowed_origins_paths =
            r::csp_allowed_origins::required_files(root, config, files)?;
        plan.dynamodb_access_safety_scans =
            r::dynamodb_access_safety::required_scans(root, config, files, sources)?;
        self.dynamodb_access_safety_files =
            plan.dynamodb_access_safety_scans.keys().cloned().collect();
        plan.complexity_paths = r::complexity::required_files(root, config, files, session)?;
        plan.nested_control_paths = r::nested_controls::required_files(config, files)?;
        self.nested_control_files = plan.nested_control_paths.iter().cloned().collect();
        plan.shared_pending_id_paths = r::shared_pending_id::required_files(config, files)?;
        self.shared_pending_id_files = plan.shared_pending_id_paths.iter().cloned().collect();
        plan.test_reliability_paths =
            r::test_reliability::required_files(root, config, files, sources)?;
        plan.playwright_fixture_support = plan
            .test_reliability_paths
            .values()
            .any(|d| d.includes_playwright_tests());
        plan.test_reliability_project_lists =
            plan.test_reliability_paths.values().any(|d| d.retry_config);
        self.test_reliability_files = plan.test_reliability_paths.keys().cloned().collect();
        self.vitest_default_exclude_files =
            plan.vitest_default_exclude_paths.iter().cloned().collect();
        self.csp_allowed_origins_files = plan.csp_allowed_origins_paths.iter().cloned().collect();
        self.complexity_files = plan.complexity_paths.keys().cloned().collect();
        self.test_body_files = plan.test_body_paths.iter().cloned().collect();
        Ok(())
    }
    pub fn needs_shared_facts(&self) -> bool {
        self.needs_other_facts
            || !self.test_import_files.is_empty()
            || self.has_companion_plan
            || !self.call_site_files.is_empty()
            || !self.comment_files.is_empty()
            || !self.vitest_default_exclude_files.is_empty()
            || !self.csp_allowed_origins_files.is_empty()
            || !self.dynamodb_access_safety_files.is_empty()
            || !self.complexity_files.is_empty()
            || !self.test_body_files.is_empty()
            || !self.nested_control_files.is_empty()
            || !self.shared_pending_id_files.is_empty()
            || !self.test_reliability_files.is_empty()
            || !self.postgres_explain_write_files.is_empty()
            || !self.runner_config_files.is_empty()
    }

    /// Files needed by the request's primary shared-facts consumers.
    ///
    /// Configured finite-set call sources are deliberately excluded here. A
    /// call source can be under `filesystem.skipDirectories`; retain only
    /// call sources that discovery already admitted to the primary scope.
    pub fn primary_files(&self, discovered: Vec<PathBuf>) -> Vec<PathBuf> {
        use no_mistakes::codebase::check_facts::ordered_path_intersection;
        if self.needs_other_facts {
            return discovered;
        }
        let mut requested = self.call_site_files.clone();
        requested.extend(self.test_import_files.iter().cloned());
        requested.extend(self.comment_files.iter().cloned());
        requested.extend(self.companion_import_files.iter().cloned());
        requested.extend(self.runner_config_files.iter().cloned());
        requested.extend(self.vitest_default_exclude_files.iter().cloned());
        requested.extend(self.csp_allowed_origins_files.iter().cloned());
        requested.extend(self.dynamodb_access_safety_files.iter().cloned());
        requested.extend(self.complexity_files.iter().cloned());
        requested.extend(self.test_body_files.iter().cloned());
        requested.extend(self.nested_control_files.iter().cloned());
        requested.extend(self.shared_pending_id_files.iter().cloned());
        requested.extend(self.test_reliability_files.iter().cloned());
        requested.extend(self.postgres_explain_write_files.iter().cloned());
        ordered_path_intersection(&requested, &discovered)
    }

    /// Call-source files absent from the request's primary fact and graph scopes.
    ///
    /// A graph-only source has richer graph facts (for example, imports) than
    /// the call-site-only supplemental variant. Recollecting it here would
    /// sparsely overwrite that entry when the fact maps are combined.
    pub fn supplemental_call_site_files(
        &self,
        primary_files: &[PathBuf],
        graph_files: &[PathBuf],
    ) -> Vec<PathBuf> {
        no_mistakes::codebase::check_facts::ordered_path_exclusion(
            &self.call_site_files,
            primary_files,
            graph_files,
        )
    }
}

pub fn prepare(
    root: &Path,
    config: &NoMistakesConfig,
    plan: &mut CheckFactPlan,
    graph_configured: bool,
    playwright_configured: bool,
) -> Result<PreparedFactDemand> {
    let needs_other_facts =
        graph_configured || playwright_configured || super::enabled::plan_requests_facts(plan);
    let mut files = no_mistakes::codebase::rules::finite_set_consistency::configure_sources(
        root, config, plan,
    )?;
    files.extend(plan.call_site_paths.iter().cloned());
    files.sort();
    files.dedup();
    plan.require_call_site_paths(&files);
    plan.vitest_default_exclude_paths =
        no_mistakes::codebase::rules::vitest_default_excludes::required_files(root, config, &[])?;
    plan.csp_allowed_origins_paths =
        no_mistakes::codebase::rules::csp_allowed_origins::required_files(root, config, &[])?;
    let mut demand = PreparedFactDemand {
        call_site_files: files,
        comment_files: plan.lint_suppression_paths.iter().cloned().collect(),
        vitest_default_exclude_files: plan.vitest_default_exclude_paths.iter().cloned().collect(),
        csp_allowed_origins_files: plan.csp_allowed_origins_paths.iter().cloned().collect(),
        runner_config_files: plan
            .integration_runner_configs
            .as_ref()
            .map(|plan| plan.paths().cloned().collect())
            .unwrap_or_default(),
        needs_other_facts,
        ..Default::default()
    };
    demand.include_companion_plan(plan);
    Ok(demand)
}

#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
#[path = "tests/finite_set_plan.rs"]
mod tests;

pub fn no_analysis_requested(
    needs_shared_facts: bool,
    filesystem_rules_configured: bool,
    playwright_rules_configured: bool,
) -> bool {
    !needs_shared_facts && !filesystem_rules_configured && !playwright_rules_configured
}
