use crate::codebase::dependencies::graph::{
    DepGraph, EdgeKind, GraphBuildPlan, GraphFiles, NodeEntry, NodeId,
};
use crate::codebase::testing_analysis::test_filter::TestFileFilter;
use crate::codebase::ts_source::facts::TsFactMap;
use crate::codebase::ts_source::relative_slash_path;
use crate::codebase::ts_symbols::ExportKind;
use anyhow::{bail, Context};
use std::collections::{BTreeMap, BTreeSet, HashSet};
use std::io::Write;

include!("impact_types.rs");
include!("impact_collect.rs");
include!("impact_split_uses.rs");
include!("impact_collect_targets.rs");
include!("impact_collect_callers.rs");
include!("impact_collect_module_reads.rs");
#[path = "impact_collect_caller_helpers.rs"]
mod impact_collect_caller_helpers;
use impact_collect_caller_helpers::{
    caller_is_target_export, is_test_like_file, legacy_call_matches_local_target,
    matches_local_callee,
};
#[path = "impact_collect_file_usage.rs"]
mod impact_collect_file_usage;
use impact_collect_file_usage::{has_file_level_import_edge, file_entry_uses_any_symbol};
include!("impact_collect_local_names.rs");
include!("impact_output.rs");

#[cfg(all(test, any(nm_shard_all, nm_shard_1)))]
#[path = "impact/tests/caller_helper_coverage.rs"]
mod impact_caller_helper_coverage;
#[cfg(all(test, any(nm_shard_all, nm_shard_2)))]
mod impact_collect_targets_tests;
#[cfg(test)]
mod impact_test_support;
#[cfg(all(test, any(nm_shard_all, nm_shard_2)))]
#[path = "impact/tests/write_errors.rs"]
mod impact_write_errors;
