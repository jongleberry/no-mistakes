// no-mistakes-disable-file test-correspondence: production module for the tests subcommand under src/tests/
use serde::{Deserialize, Serialize};

/// Whether `tests plan` scoped its graph to the whole repository or to
/// declared projects plus framework/runner seeds and their import closure.
#[derive(Serialize, Deserialize, Debug, Clone, Copy, PartialEq, Eq, Default)]
#[serde(rename_all = "kebab-case")]
pub enum PlanInventoryScope {
    #[default]
    Repository,
    Projects,
}

/// Disjoint per-source counts of files included in the planner graph inventory.
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Eq, Default)]
pub struct PlanInventorySources {
    pub repository: usize,
    pub projects: usize,
    pub runner_tests: usize,
    pub runner_setups: usize,
    pub framework_scope: usize,
    pub imports: usize,
    pub explicit_inputs: usize,
}

/// Matched non-skipped file count for one declared `projects.<name>` entry.
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Eq)]
pub struct PlanInventoryProject {
    pub name: String,
    pub files: usize,
}

/// Summary of the file inventory analyzed by `tests plan`, grouped by source.
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Eq, Default)]
pub struct PlanInventory {
    pub scope: PlanInventoryScope,
    pub total_files: usize,
    pub skipped_files: usize,
    pub sources: PlanInventorySources,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub projects: Vec<PlanInventoryProject>,
}
