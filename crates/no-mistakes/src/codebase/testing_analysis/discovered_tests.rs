use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, BTreeSet},
    path::PathBuf,
};

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct TestExecutionTarget {
    pub runner: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub config: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cwd: Option<String>,
    #[serde(default, skip_serializing_if = "is_false")]
    pub workspace: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub project: Option<String>,
    pub base_command: Vec<String>,
    pub runner_args: Vec<String>,
}

#[doc(hidden)]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DiscoveryProjectWarning {
    pub r#type: String,
    pub file: String,
    pub message: String,
}

#[derive(Debug, Clone)]
pub struct AdditionalConfig {
    pub command: String,
    pub project: Option<String>,
    pub path: String,
}

#[doc(hidden)]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UnconfiguredSwiftTest {
    pub path: PathBuf,
    pub package_root: Option<PathBuf>,
}

#[derive(Debug, Clone, Default)]
pub struct DiscoveredTests {
    pub tests: Vec<PathBuf>,
    pub targets_by_path: BTreeMap<PathBuf, Vec<TestExecutionTarget>>,
    pub used_fallback: bool,
    pub additional_configs: BTreeMap<PathBuf, Vec<AdditionalConfig>>,
    /// Files a test glob matched by folder although they hold no tests. They
    /// are not in `tests`: a change to one is planned as a source change.
    #[doc(hidden)]
    pub support: BTreeSet<PathBuf>,
    #[doc(hidden)]
    pub unconfigured_swift_tests: Vec<UnconfiguredSwiftTest>,
    #[doc(hidden)]
    pub warnings: Vec<DiscoveryProjectWarning>,
    #[doc(hidden)]
    pub failed_projects: Vec<(String, String)>,
    // Indices refer to the prepared runner catalog, independent of execution targets.
    #[doc(hidden)]
    pub matcher_fallback_projects_by_path: BTreeMap<PathBuf, Vec<usize>>,
    #[doc(hidden)]
    pub(crate) project_count: usize,
    /// Tests whose command fails as printed, for a plan that selects them.
    #[doc(hidden)]
    pub command_warnings: BTreeMap<PathBuf, DiscoveryProjectWarning>,
    // A plan may synthesize targets absent from the catalog. Preserve the
    // compiled scope that filtered it so those targets obey the same rules.
    pub scope: Option<std::sync::Arc<DiscoveryScope>>,
}

#[derive(Debug)]
pub struct DiscoveryScope {
    pub include: Option<globset::GlobSet>,
    pub exclude: Option<globset::GlobSet>,
    pub requested: crate::codebase::rules::path_filter::GlobMatcher,
}

impl DiscoveryScope {
    pub fn allows(&self, relative: &str) -> bool {
        self.include
            .as_ref()
            .is_none_or(|set| set.is_match(relative))
            && self
                .exclude
                .as_ref()
                .is_none_or(|set| !set.is_match(relative))
            && (self.requested.is_empty() || self.requested.is_match(relative))
    }
}

impl DiscoveredTests {
    /// Whether runner configuration produced project evidence before test-file matching.
    #[doc(hidden)]
    pub fn has_runner_projects(&self) -> bool {
        self.project_count > 0
    }

    pub fn allows_fallback(&self, relative: &str) -> bool {
        self.scope
            .as_ref()
            .is_none_or(|scope| scope.allows(relative))
    }
}

fn is_false(value: &bool) -> bool {
    !value
}
