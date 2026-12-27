use super::options::{playwright_options, project_options};
use super::types::{AnalyzeProjectOptions, AnalyzeReportRequest};
use crate::options::{PlaywrightOptions, ProjectOptions};
use anyhow::{bail, Context, Result};
use no_mistakes::codebase::dependencies::graph::GraphBuildPlan;
use no_mistakes::codebase::dependencies::{
    relationship_filter, Direction, SharedTraversalContext, SnapshotTraversalPreparation,
};
use serde_json::{value::RawValue, Value};
use std::collections::HashMap;
use std::path::{Path, PathBuf};

mod queue;
use queue::{demand_per_item_calls, QueueReports};

include!("context/check_types.rs");
include!("context/ci_topology.rs");
include!("context/prepare_playwright_files.rs");
include!("context/check_prepare.rs");
include!("context/check_run.rs");
include!("context/scope_types.rs");
include!("context/domain_facts.rs");
include!("context/scope_prepare.rs");
include!("context/scope_prepare_with_cache.rs");
include!("context/supplemental_call_sites.rs");
include!("context/scope_materialize.rs");
include!("context/scope_seed_shared_graph.rs");
include!("context/scope_seed_import.rs");
include!("context/scope_admit_skipped.rs");
include!("context/scope_seed_symbols.rs");
include!("context/traversal_report_keys.rs");
include!("context/scope_derived_resolve.rs");
include!("context/scope_graph_reports.rs");
include!("context/scope_project_reports.rs");
include!("context/scope_cached_reports.rs");
include!("context/command_reports.rs");
include!("context/source_groups.rs");
include!("context/api.rs");
include!("context/batch_ignore_scope.rs");
include!("context/api_reports.rs");
include!("context/sql_relations.rs");
include!("context/string_literals.rs");
include!("context/static_call_properties.rs");
include!("context/scope_helpers.rs");
include!("context/plan_helpers.rs");
include!("context/target_helpers.rs");
include!("context/playwright_helpers.rs");
include!("context_render.rs");

fn json_raw_bytes(bytes: Vec<u8>) -> Result<Box<RawValue>> {
    Ok(RawValue::from_string(String::from_utf8(bytes)?)?)
}

#[cfg(test)]
mod api_tests;
#[cfg(test)]
mod check_types_tests;
#[cfg(test)]
mod scope_boundary_tests;
#[cfg(test)]
mod scope_derived_resolve_tests;
#[cfg(test)]
mod scope_helpers_tests;
#[cfg(test)]
mod tests;

#[cfg(test)]
mod deadline_evidence_tests;
#[cfg(test)]
mod derived_resolve_agreement_tests;
#[cfg(test)]
mod mixed_catalog_batch_tests;

use super::report_adapter::{json_raw_report, json_raw_text};

#[cfg(test)]
mod scope_admit_skipped_tests;
#[cfg(test)]
#[path = "context/skipped_batch_parity_tests.rs"]
mod skipped_batch_parity_tests;
#[cfg(test)]
#[path = "context/sql_relations_executors_tests.rs"]
mod sql_relations_executors_tests;
#[cfg(test)]
#[path = "context/sql_relations_tests.rs"]
mod sql_relations_tests;
#[cfg(test)]
#[path = "context/static_call_properties_tests.rs"]
mod static_call_properties_tests;
#[cfg(test)]
#[path = "context/string_literals_tests.rs"]
mod string_literals_tests;
