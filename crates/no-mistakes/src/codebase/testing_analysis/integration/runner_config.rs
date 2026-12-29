use super::{ConfigProject, FileAnalysis, Framework};
use crate::codebase::check_outcome::CheckInputFailure;
use std::collections::{BTreeMap, BTreeSet, HashSet};
use std::path::{Path, PathBuf};

#[derive(Clone)]
pub(crate) struct RunnerConfigFactPlan {
    pub(crate) root: PathBuf,
    pub(crate) primary_files: HashSet<PathBuf>,
    pub(crate) graph_files: HashSet<PathBuf>,
    pub(crate) primary_plan: crate::codebase::check_facts::CheckFactPlan,
    pub(crate) integration_discovery: crate::codebase::check_facts::FamilyPathScope,
    pub(crate) graph_plan: crate::codebase::check_facts::CheckFactPlan,
    pub(crate) playwright: Option<crate::codebase::check_facts::PlaywrightFactPlan>,
}

#[derive(Clone)]
pub(crate) struct RunnerConfigSpec {
    pub(crate) framework: Framework,
    pub(crate) raw: String,
    pub(crate) path: PathBuf,
}

#[derive(Clone)]
pub struct PreparedIntegrationRunnerConfigs {
    pub(crate) root: PathBuf,
    pub(crate) specs: Vec<RunnerConfigSpec>,
    pub(crate) vitest_directories: BTreeMap<String, String>,
    pub(crate) deadline_runners: BTreeSet<&'static str>,
    pub(crate) tsconfig_catalog: std::sync::Arc<crate::codebase::ts_resolver::TsConfigCatalog>,
    pub(crate) visible_files: crate::codebase::analysis_session::PreparedVisible,
    pub(crate) sources: Option<std::sync::Arc<crate::codebase::ts_source::SourceStore>>,
}

impl PreparedIntegrationRunnerConfigs {
    /// Selected runner configuration paths borrowed by the owning CLI request.
    #[doc(hidden)]
    pub fn paths(&self) -> impl Iterator<Item = &PathBuf> {
        self.specs.iter().map(|spec| &spec.path)
    }

    pub(crate) fn contains(&self, path: &Path) -> bool {
        let path = crate::codebase::ts_resolver::normalize_path(path);
        self.specs.iter().any(|spec| spec.path == path)
    }
}

#[derive(Clone)]
pub(crate) struct ProjectResult {
    pub(crate) framework: Framework,
    pub(crate) raw: String,
    pub(crate) projects: Result<Vec<ConfigProject>, CheckInputFailure>,
    pub(crate) deadline_error: Option<String>,
}

#[derive(Clone, Default)]
#[doc(hidden)]
pub struct RunnerConfigFileFacts {
    /// Missing inputs retain evidence without satisfying legacy integration coverage.
    pub(crate) unavailable: bool,
    pub(crate) results: Vec<ProjectResult>,
    pub(crate) analyses: BTreeMap<PathBuf, FileAnalysis>,
    pub(crate) has_config_export: bool,
    /// Written Vitest test patterns for broad rule fallback, separate from effective projects.
    pub vitest_patterns: WrittenPatterns,
    /// Vitest configs behind these results whose projects are not proven.
    pub unresolved_vitest: BTreeMap<PathBuf, u32>,
}

#[derive(Clone, Default)]
#[doc(hidden)]
pub struct WrittenPatterns {
    pub include: Vec<String>,
    pub exclude: Vec<String>,
}
