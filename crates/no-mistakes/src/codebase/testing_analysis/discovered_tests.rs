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

#[derive(Debug, Clone, Default)]
pub struct DiscoveredTests {
    pub tests: Vec<PathBuf>,
    pub targets_by_path: BTreeMap<PathBuf, Vec<TestExecutionTarget>>,
    pub used_fallback: bool,
    /// Files a test glob matched by folder although they hold no tests. They
    /// are not in `tests`: a change to one is planned as a source change.
    #[doc(hidden)]
    pub support: BTreeSet<PathBuf>,
    #[doc(hidden)]
    pub warnings: Vec<DiscoveryProjectWarning>,
    #[doc(hidden)]
    pub failed_projects: Vec<(String, String)>,
    // Indices refer to the prepared runner catalog, independent of execution targets.
    pub(crate) matcher_fallback_projects_by_path: BTreeMap<PathBuf, Vec<usize>>,
    /// Tests whose command fails as printed, for a plan that selects them.
    pub(crate) command_warnings: BTreeMap<PathBuf, DiscoveryProjectWarning>,
}

fn is_false(value: &bool) -> bool {
    !value
}
