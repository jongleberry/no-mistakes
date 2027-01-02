use super::types::{ConfigProject, FileAnalysis, Framework};
use crate::codebase::check_outcome::CheckInputFailure;
pub use crate::codebase::testing_analysis::integration::PreparedIntegrationRunnerConfigs;
pub(crate) use crate::codebase::testing_analysis::integration::{
    ProjectResult, RunnerConfigFactPlan, RunnerConfigFileFacts, RunnerConfigSpec,
};
use anyhow::Result;
use std::collections::{BTreeMap, HashSet};
use std::path::PathBuf;

mod cache;
pub use cache::{PlaywrightConfigProjects, VitestPlanGaps};
pub(crate) mod deadline_evidence;
mod prepared;
#[cfg(any(test, feature = "test-support"))]
#[path = "../runner_config_access.rs"]
mod runner_config_access;
#[cfg(all(test, any(nm_shard_all, nm_shard_1)))]
mod tests;
#[doc(hidden)]
pub use cache::with_request_sources;
pub(in crate::integration_tests) use cache::{
    cached_sources, read_request_source, read_runner_config, scoped_resolver, with_program,
};
pub(in crate::integration_tests) use cache::{
    forget_ignored_jest_projects, linked_visible_files, record_jest_gap, record_jest_gap_at,
    record_plain_config, record_playwright_config_projects, record_storybook_project,
    record_unresolved_jest_config, record_unresolved_projects, record_unresolved_vitest_projects,
    record_vitest_pattern_gap, record_vitest_source_gap, without_jest_gaps,
};
pub(crate) use cache::{
    take_jest_gaps, take_linked_roots, take_playwright_config_projects, take_unresolved_projects,
    take_vitest_plan_gaps, with_unresolved_vitest_projects, LinkedDiscoveryRoot,
};
#[doc(hidden)]
pub use prepared::prepare_dynamic_configs;
pub use prepared::{configured_runner_config_dirs, configured_runner_config_dirs_from_visible};
pub(crate) use prepared::{
    prepare, prepare_vitest_configs_with_catalog, prepare_with_catalog_and_sources,
};
pub use prepared::{
    prepare_runner_configs_with_catalog, prepare_runner_configs_with_deadline_evidence,
};

impl RunnerConfigFileFacts {
    #[doc(hidden)]
    pub fn has_config_export(&self) -> bool {
        self.has_config_export
    }
    pub(crate) fn covers_spec(&self, framework: Framework, raw: &str) -> bool {
        self.results
            .iter()
            .any(|result| result.framework == framework && result.raw == raw)
    }

    pub(crate) fn merge(&mut self, other: Self) {
        if !self
            .results
            .iter()
            .any(|result| result.framework == Framework::Vitest)
        {
            self.vitest_patterns = other.vitest_patterns;
        }
        self.has_config_export |= other.has_config_export;
        self.unresolved_vitest.extend(other.unresolved_vitest);
        for result in other.results {
            if !self.covers_spec(result.framework, &result.raw) {
                self.results.push(result);
            }
        }
        for (path, analysis) in other.analyses {
            self.analyses.entry(path).or_insert(analysis);
        }
    }

    #[doc(hidden)]
    pub fn vitest_projects(&self) -> Option<Result<Vec<ConfigProject>, CheckInputFailure>> {
        self.projects_for(Framework::Vitest)
    }

    #[doc(hidden)]
    pub fn projects_for(
        &self,
        framework: Framework,
    ) -> Option<Result<Vec<ConfigProject>, CheckInputFailure>> {
        self.results
            .iter()
            .find(|result| result.framework == framework)
            .map(|result| result.projects.clone())
    }
}

#[derive(Clone, Default)]
#[doc(hidden)]
pub struct ParsedRunnerConfigs {
    files: BTreeMap<PathBuf, RunnerConfigFileFacts>,
    analyses: BTreeMap<PathBuf, FileAnalysis>,
}

impl ParsedRunnerConfigs {
    pub(crate) fn with_files(files: BTreeMap<PathBuf, RunnerConfigFileFacts>) -> Self {
        let analyses = files
            .values()
            .flat_map(|facts| facts.analyses.iter())
            .map(|(path, analysis)| (path.clone(), analysis.clone()))
            .collect();
        Self { files, analyses }
    }

    pub(crate) fn covers(&self, plan: &PreparedIntegrationRunnerConfigs) -> bool {
        plan.specs.iter().all(|spec| {
            !plan.visible_files.contains(&spec.path)
                || self.files.get(&spec.path).is_some_and(|facts| {
                    !facts.unavailable && facts.covers_spec(spec.framework, &spec.raw)
                })
        })
    }

    pub(crate) fn analyses_for(&self, source_files: &[PathBuf]) -> BTreeMap<PathBuf, FileAnalysis> {
        let source_files = source_files.iter().collect::<HashSet<_>>();
        let mut analyses = BTreeMap::new();
        for (path, analysis) in &self.analyses {
            if source_files.contains(path) {
                analyses.insert(path.clone(), analysis.clone());
            }
        }
        analyses
    }

    /// The Vitest configs behind the planned ones that were not fully read.
    pub(crate) fn unread_vitest(
        &self,
        plan: &PreparedIntegrationRunnerConfigs,
    ) -> BTreeMap<PathBuf, u32> {
        plan.specs
            .iter()
            .filter(|spec| spec.framework == Framework::Vitest)
            .filter_map(|spec| self.files.get(&spec.path))
            .flat_map(|file| file.unresolved_vitest.clone())
            .collect()
    }

    pub(crate) fn projects_for(
        &self,
        plan: &PreparedIntegrationRunnerConfigs,
        framework: Framework,
    ) -> Result<Vec<ConfigProject>> {
        let mut projects = Vec::new();
        for spec in plan.specs.iter().filter(|spec| spec.framework == framework) {
            if !plan.visible_files.contains(&spec.path) {
                anyhow::bail!(
                    "{} config does not exist: {}",
                    framework.as_str(),
                    spec.path.display()
                );
            }
            let Some(file) = self.files.get(&spec.path) else {
                return Err(anyhow::anyhow!(
                    "missing prepared {} config: {}",
                    framework.as_str(),
                    spec.raw
                ));
            };
            let result = file
                .results
                .iter()
                .find(|result| result.framework == framework && result.raw == spec.raw)
                .expect("prepared runner config result must match its spec");
            projects.extend(result.projects.clone().map_err(anyhow::Error::from)?);
        }
        Ok(projects)
    }
}
