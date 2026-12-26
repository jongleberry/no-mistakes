use super::plan::{
    impact_reason_label, path_confidence, relative_path, slash_node_name, PathParents,
    ReachableTestPaths,
};
use super::search_strength::StrongestFirst;
use super::{
    push_resource_diagnostics, Confidence, ImpactReason, SelectedTest, Warning, WarningKey,
};
use no_mistakes::codebase::dependencies::graph::{DepGraph, EdgeKind, NodeId};
use no_mistakes::config::v2::schema::TestPlanGroupType;
use std::collections::{BTreeMap, HashMap, HashSet, VecDeque};
use std::path::{Path, PathBuf};

mod coverage_group;
mod hint_emit;
use hint_emit::{
    append_queue_hint_candidates, append_removed_id_candidates, append_route_hint_candidates,
};
#[cfg(all(test, any(nm_shard_all, nm_shard_2)))]
mod tests;
#[derive(Clone, Copy)]
pub(super) struct CandidateContext<'a> {
    pub(super) root: &'a Path,
    pub(super) changed_files: &'a [PathBuf],
    pub(super) graph: &'a DepGraph,
    pub(super) all_tests: &'a [PathBuf],
    pub(super) all_test_set: &'a HashSet<PathBuf>,
    pub(super) test_filter: &'a no_mistakes::codebase::test_filter::TestFileFilter,
    pub(super) used: &'a HashSet<String>,
    pub(super) hints: &'a CoverageHints,
}

#[derive(Clone, Copy)]
pub(super) struct HintScope<'a> {
    pub(super) root: &'a Path,
    pub(super) all_test_set: &'a HashSet<PathBuf>,
    pub(super) test_filter: &'a no_mistakes::codebase::test_filter::TestFileFilter,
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
pub(super) struct CoverageHints {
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
pub(super) fn group_candidates(
    group: TestPlanGroupType,
    framework: super::args::TestFramework,
    context: CandidateContext<'_>,
    warnings: &mut Vec<Warning>,
    warnings_seen: &mut HashSet<WarningKey>,
) -> Vec<SelectedTest> {
    match group {
        TestPlanGroupType::Direct => direct_candidates(context, warnings, warnings_seen),
        TestPlanGroupType::Coverage | TestPlanGroupType::Dependencies => {
            graph_candidates(group, framework, context, warnings, warnings_seen)
        }
        TestPlanGroupType::Sample => {
            sample_candidates(context.root, context.all_tests, context.used)
        }
    }
}

/// Frameworkless queries also follow named first hops because they have no
/// separate configured group handling confirmed project dependencies.
pub(super) fn traverse_playwright_spec(
    graph: &DepGraph,
    filter: &no_mistakes::codebase::test_filter::TestFileFilter,
    file: &Path,
    relative: &str,
) -> bool {
    graph.is_playwright_prerequisite(file)
        || (filter.is_playwright_member(relative)
            && traverse_direct_test(
                super::args::TestFramework::Playwright,
                graph,
                &NodeId::file(file),
            ))
}

include!("direct.rs");
include!("graph.rs");
include!("bfs.rs");
include!("selected.rs");
