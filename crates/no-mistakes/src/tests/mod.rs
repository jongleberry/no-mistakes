use anyhow::Result;
use std::process::ExitCode;

mod warning_files;
#[doc(hidden)]
pub use warning_files::WarningFiles;
pub mod args;
pub mod changed_files;
#[doc(hidden)]
pub mod comment_render;
pub mod config_invalidation;
pub mod configured_plan;
pub mod configured_plan_candidates;
pub mod diff_parser;
pub mod dotnet_dependency_changes;
#[doc(hidden)]
pub mod entrypoint_diagnostics;
pub mod git_diff;
#[doc(hidden)]
pub mod hooks;
pub mod impact_graph;
mod impacted_checks_args;
pub mod json_assets;
pub mod lockfile_changes;
pub mod package_manifest_changes;
pub mod plan;
pub mod plan_output;
pub mod prepared_plan;
mod search_strength;
pub mod setup_candidates;
pub mod storage_candidates;
pub mod storage_dependents;
pub mod swift_manifest_changes;
pub mod swift_resolved_changes;
#[doc(hidden)]
#[path = "targets/commands.rs"]
pub mod targets_commands;
#[doc(hidden)]
#[path = "targets/directory.rs"]
pub mod targets_directory;
#[doc(hidden)]
pub mod task_inputs;
#[doc(hidden)]
pub mod timing;

mod plan_finish;
mod plan_incompleteness;
mod plan_inventory;
mod python_warnings;
pub(crate) mod queue_globs;
#[doc(hidden)]
pub mod stderr_warnings;
#[doc(hidden)]
pub mod unread_markdown;
#[doc(hidden)]
pub mod unresolved_config;
pub use plan_incompleteness::{PlanIncompleteness, PlanIncompletenessKind};
pub use plan_inventory::{
    PlanInventory, PlanInventoryProject, PlanInventoryScope, PlanInventorySources,
};

pub use args::TestsArgs;
pub use args::*;
pub use impacted_checks_args::ImpactedChecksArgs;

mod plan_types;
pub use plan_types::*;

pub use crate::playwright::plan_warnings::{
    push_edge_warning, push_resource_diagnostics, push_unique_warnings,
    untraceable_package_dependency_warning, via_details_from_edges, warning_key, WarningKey,
};

pub fn run(args: TestsArgs) -> Result<ExitCode> {
    match args.command {
        TestsCommand::Plan(sub_args) => plan::run(*sub_args),
        TestsCommand::Targets(sub_args) => (hooks::installed().run_targets)(sub_args),
        TestsCommand::Impact(sub_args) => (hooks::installed().run_impact)(sub_args),
        TestsCommand::Why(sub_args) => (hooks::installed().run_why)(sub_args),
        TestsCommand::Comment(sub_args) => (hooks::installed().run_comment)(sub_args),
        TestsCommand::Graph(sub_args) => (hooks::installed().run_graph)(sub_args),
        TestsCommand::Audit(sub_args) => (hooks::installed().run_audit)(sub_args),
    }
}

const _: fn(TestsArgs) -> Result<ExitCode> = run;
pub(crate) fn run_reverse_query_test_impact(
    input: crate::codebase::testing_analysis::ReverseQueryTestImpactInput<'_>,
) -> Result<(Vec<String>, crate::codebase::ts_source::facts::TsFactMap)> {
    (hooks::installed().run_reverse_query_test_impact)(input)
}

pub use impact_graph::{
    build_test_impact_graph, build_test_impact_graph_for_reverse_query_with_prepared,
    ReverseQueryImpactRequest,
};

#[cfg(all(test, any(nm_shard_all, nm_shard_1)))]
#[path = "mod_serde_tests.rs"]
mod serde_tests;
