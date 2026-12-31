mod saved;

use super::{PlanIncompleteness, PlanInventory};
use no_mistakes::codebase::test_discovery::TestExecutionTarget;
use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Eq, Default)]
pub struct TestPlan {
    /// Complete normalized changed-file inventory used to prepare this plan.
    #[serde(default)]
    pub changed_files: Vec<String>,
    /// Changed paths missing from selected tests and their reasons before optional widening.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub unaccounted_changed_files: Vec<String>,
    pub selected_tests: Vec<SelectedTest>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub groups: Vec<TestPlanGroupResult>,
    pub warnings: Vec<Warning>,
    pub fallback_triggered: bool,
    pub fallback_reason: Option<String>,
    /// Dependency coverage this plan could not finish. `fallback_triggered` is
    /// not a completeness guarantee: a scoped setup fallback can still be true
    /// while manifest or lockfile baselines are missing.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub incomplete: Vec<PlanIncompleteness>,
    /// Selected tests grouped by runner/config/project for CI command assembly.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub execution_targets: Vec<GroupedExecutionTarget>,
    /// Markdown comment, present when `includeComment` / `--include-comment` is set.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub comment: Option<String>,
    /// Summary of the file inventory analyzed for this plan, grouped by source.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub inventory: Option<PlanInventory>,
}

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Eq, Default)]
pub struct GroupedExecutionTarget {
    pub runner: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub config: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cwd: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub project: Option<String>,
    /// Path-prefix display name, such as a Swift package root.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    pub base_command: Vec<String>,
    /// Runner flags without test file paths.
    pub runner_args: Vec<String>,
    pub test_files: Vec<String>,
}

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Eq)]
pub struct SelectedTest {
    pub test_file: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kind: Option<SelectedTestKind>,
    #[serde(flatten)]
    pub native_scope: NativeScope,
    pub confidence: Confidence,
    pub reasons: Vec<ImpactReason>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub targets: Vec<TestExecutionTarget>,
}

#[derive(Serialize, Deserialize, Debug, Default, Clone, PartialEq, Eq)]
pub struct NativeScope {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub full_suite: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub full_suite_reason: Option<String>,
}

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum SelectedTestKind {
    Support,
}

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Eq)]
pub struct TestPlanGroupResult {
    pub r#type: String,
    pub selected: Vec<String>,
    pub remaining: usize,
    pub limit: Option<usize>,
    #[serde(flatten)]
    pub truncation: Option<GroupTruncation>,
}

/// Counts at the point the group spends its budget, before any later narrowing.
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Eq)]
pub struct GroupTruncation {
    pub truncated: bool,
    pub selected_count: usize,
    pub candidate_count: usize,
}

impl GroupTruncation {
    pub fn new(selected_count: usize, candidate_count: usize) -> Option<Self> {
        (selected_count < candidate_count).then_some(Self {
            truncated: true,
            selected_count,
            candidate_count,
        })
    }
}

impl TestPlanGroupResult {
    #[doc(hidden)]
    pub fn extend_candidates(&mut self, picked: impl Iterator<Item = String>, count: usize) {
        let previous = self
            .truncation
            .as_ref()
            .map_or(self.selected.len(), |t| t.candidate_count);
        self.selected.extend(picked);
        self.truncation = GroupTruncation::new(self.selected.len(), previous + count);
    }
}

#[derive(Serialize, Deserialize, Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
#[serde(rename_all = "lowercase")]
pub enum Confidence {
    Low = 0,
    Medium = 1,
    High = 2,
}

impl Confidence {
    pub fn display_emoji(self) -> &'static str {
        match self {
            Confidence::Low => "🔴 Low",
            Confidence::Medium => "🟡 Medium",
            Confidence::High => "🟢 High",
        }
    }
}

mod node;
mod reason;
mod warning;
pub use node::PathNode;
pub use reason::PackageReasons;
pub use reason::{ImpactReason, ReasonEdges, ReasonPath};

/// Debug provenance for an edge in a selected test-impact path.
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Eq, Hash)]
#[serde(tag = "type", rename_all = "kebab-case")]
pub enum ImpactEdgeDetail {
    Resource {
        consumer_file: String,
        call_sites: Vec<ResourceCallSite>,
    },
    VitestSetup {
        field: String,
    },
    JsonAssetKey {
        keys: Vec<String>,
    },
}

/// One static resource API call that contributed to a resource graph edge.
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Eq, Hash)]
pub struct ResourceCallSite {
    pub call_kind: String,
    pub line: u32,
}

impl Ord for ResourceCallSite {
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        (self.line, &self.call_kind).cmp(&(other.line, &other.call_kind))
    }
}

impl PartialOrd for ResourceCallSite {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Eq)]
pub struct Warning {
    pub r#type: String,
    pub message: String,
    pub file: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub line: Option<u32>,
}

impl SelectedTest {
    #[doc(hidden)]
    pub fn is_cargo_doctest_only(&self) -> bool {
        !self.targets.is_empty()
            && self.targets.iter().all(|target| {
                target.runner == "cargo" && target.runner_args.iter().any(|arg| arg == "--doc")
            })
    }
}
