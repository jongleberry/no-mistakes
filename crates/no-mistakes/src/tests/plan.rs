use super::{
    push_resource_diagnostics, search_strength::StrongestFirst, via_details_from_edges,
    warning_key, Confidence, ImpactEdgeDetail, ImpactReason, PlanArgs, ResourceCallSite,
    SelectedTest, TestPlan, Warning, WarningKey,
};
use anyhow::Result;
use no_mistakes::codebase::dependencies::graph::{queue_job_label, DepGraph, EdgeKind, NodeId};
use no_mistakes::codebase::rules::path_filter::GlobMatcher;
use no_mistakes::codebase::test_filter::TestFileFilter;
use std::collections::{HashMap, HashSet, VecDeque};
use std::path::{Path, PathBuf};

include!("plan_extra_inputs.rs");
pub mod angular;
mod angular_reports;
pub mod changes;
pub mod deleted_imports;
pub use deleted_imports::{configured_deleted_imports, deleted_group_candidates, import_deletions};
pub mod dotnet_warnings;
pub mod global_config;
pub mod junit_settings;
pub mod size;
pub mod symfony;
pub mod threshold;
pub use threshold::FullSuiteThreshold;
pub mod trace_changed;
mod trace_warnings;
pub use global_config::global_config_trigger;

/// Key `selected_map` with native OS path semantics so distinct Unix backslash filenames stay separate.
pub fn merge_selected_by_test_file(
    root: &Path,
    selected_map: &mut HashMap<PathBuf, SelectedTest>,
    candidate: &SelectedTest,
) {
    selected_map
        .entry(crate::config::resolve(
            root,
            Path::new(&candidate.test_file),
        ))
        .and_modify(|existing| {
            crate::tests::configured_plan_candidates::merge_selected(existing, candidate);
        })
        .or_insert_with(|| candidate.clone());
}

include!("plan_bfs.rs");
include!("plan_node_names.rs");
include!("plan_resource_details.rs");
