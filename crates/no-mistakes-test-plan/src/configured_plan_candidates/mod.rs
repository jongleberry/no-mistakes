#[doc(hidden)]
pub mod dotnet_inputs;
mod dotnet_links;
mod kotlin_extensions;
pub mod vitest_mocks;
use crate::plan::{
    impact_reason_label, path_confidence, relative_path, slash_node_name, PathParents,
    ReachableTestPaths,
};
use crate::search_strength::StrongestFirst;
use no_mistakes_core::codebase::dependencies::graph::{DepGraph, EdgeKind, NodeId};
use no_mistakes_core::config::v2::schema::TestPlanGroupType;
use no_mistakes_core::tests::{
    push_resource_diagnostics_for_framework, Confidence, ImpactReason, SelectedTest, Warning,
    WarningKey,
};
use std::collections::{BTreeMap, HashMap, HashSet, VecDeque};
use std::path::{Path, PathBuf};

mod coverage_group;
mod hint_emit;
use hint_emit::{
    append_queue_hint_candidates, append_removed_id_candidates, append_route_hint_candidates,
};
#[cfg(test)]
mod tests;
#[derive(Clone, Copy)]
pub struct CandidateContext<'a> {
    pub dotnet: Option<dotnet_inputs::Projects<'a>>,
    pub vitest_mocks: Option<&'a vitest_mocks::VitestMockFilter<'a>>,
    pub reason_limit: usize,
    pub root: &'a Path,
    pub changed_files: &'a [PathBuf],
    pub graph: &'a DepGraph,
    pub all_tests: &'a [PathBuf],
    pub support: &'a std::collections::BTreeSet<PathBuf>,
    pub all_test_set: &'a HashSet<PathBuf>,
    pub test_filter: &'a no_mistakes_core::codebase::test_filter::TestFileFilter,
    pub used: &'a HashSet<String>,
    pub hints: &'a CoverageHints,
}

#[derive(Clone, Copy)]
pub(super) struct HintScope<'a> {
    pub(super) root: &'a Path,
    pub(super) all_test_set: &'a HashSet<PathBuf>,
    pub(super) test_filter: &'a no_mistakes_core::codebase::test_filter::TestFileFilter,
    pub(super) used: &'a HashSet<String>,
}

impl<'a> CandidateContext<'a> {
    pub(super) fn hint_scope(&self) -> HintScope<'a> {
        HintScope {
            root: self.root,
            all_test_set: self.all_test_set,
            test_filter: self.test_filter,
            used: self.used,
        }
    }
}

/// `(binding, kind, name)` triple shared with the hint pipeline. Re-exported
/// here so the public field types stay readable instead of expanding to the
/// full 3-tuple.
pub(super) type QueueIdent = (Option<String>, String, String);
/// Extra coverage signals derived from a unified diff that the BFS over the
/// dep graph cannot recover on its own. Carries identifiers that the diff
/// removed across every identifier-keyed edge kind, paired with a reverse
/// index from each identifier to the test files that still reference it.
///
/// Empty when no diff body is available, which is the case for
/// `--changed-file`-only invocations.
#[derive(Default)]
pub struct CoverageHints {
    pub removed_selectors: BTreeMap<PathBuf, Vec<(String, String)>>,
    pub selector_dependents: HashMap<(String, String), Vec<PathBuf>>,
    /// Per-file removed route path strings (e.g. `/account/settings`).
    pub removed_route_paths: BTreeMap<PathBuf, Vec<String>>,
    /// Reverse index: route path string → tests still navigating to it.
    pub route_path_dependents: HashMap<String, Vec<PathBuf>>,
    /// Per-file removed queue identifiers tagged with `(binding, kind, name)`:
    /// `(Some("emailQueue"), "job", "sync")` for `emailQueue.add("sync")`
    /// and `addBulk([{ name: "sync" }, ...])` removals, and
    /// `(None, "queue", name)` for `new Worker(...)`, `createQueue(...)`,
    /// and `new Queue(...)` removals (these don't carry a relevant binding
    /// — they *define* the queue). The binding scope keeps two queues that
    /// happen to share a job name (`emailQueue.add("sync")` vs
    /// `billingQueue.add("sync")`) from matching each other's dependents.
    pub removed_queue_jobs: BTreeMap<PathBuf, Vec<QueueIdent>>,
    /// Reverse index keyed on `(binding, kind, name)` matching the value
    /// shape above. `(Some("emailQueue"), "job", ...)` maps to files that
    /// still enqueue that job via `emailQueue.add(...)`/`.addBulk(...)`;
    /// `(None, "queue", ...)` maps to files that declare a worker or
    /// factory for that queue name (`new Worker(...)`, `createQueue(...)`,
    /// `new Queue(...)`).
    pub queue_job_dependents: HashMap<QueueIdent, Vec<PathBuf>>,
    /// Per-file removed HTTP call paths (e.g. `/api/users`).
    pub removed_http_paths: BTreeMap<PathBuf, Vec<String>>,
    /// Reverse index: HTTP call path → files that still call it.
    pub http_path_dependents: HashMap<String, Vec<PathBuf>>,
}
impl CoverageHints {
    fn is_empty(&self) -> bool {
        self.removed_selectors.is_empty()
            && self.removed_route_paths.is_empty()
            && self.removed_queue_jobs.is_empty()
            && self.removed_http_paths.is_empty()
    }
}
pub fn group_candidates(
    group: TestPlanGroupType,
    framework: no_mistakes_core::tests::args::TestFramework,
    context: CandidateContext<'_>,
    warnings: &mut Vec<Warning>,
    warnings_seen: &mut HashSet<WarningKey>,
) -> Vec<SelectedTest> {
    match group {
        TestPlanGroupType::Direct => direct_candidates(framework, context, warnings, warnings_seen),
        TestPlanGroupType::Coverage | TestPlanGroupType::Dependencies => {
            graph_candidates(group, framework, context, warnings, warnings_seen)
        }
        TestPlanGroupType::Sample => {
            sample_candidates(context.root, context.all_tests, context.used)
        }
    }
}

include!("direct.rs");
include!("graph.rs");
include!("bfs.rs");
include!("selected.rs");
