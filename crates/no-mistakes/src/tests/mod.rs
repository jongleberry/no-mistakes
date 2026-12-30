use anyhow::Result;
use std::process::ExitCode;

mod warning_files;
use warning_files::WarningFiles;
pub mod args;
pub mod audit;
pub mod changed_files;
pub mod comment;
pub mod config_invalidation;
pub mod configured_plan;
pub mod configured_plan_candidates;
pub mod diff_parser;
pub mod dotnet_dependency_changes;
mod entrypoint_diagnostics;
pub mod git_diff;
pub mod graph;
pub mod impact;
mod impact_graph;
// Belongs to the testing family; files stay in src/impacted_checks/ so
// .ast-grep/rules/no-aggregate-standalone-analysis.yml (ignores **/tests/**) keeps covering them.
#[path = "../impacted_checks/mod.rs"]
pub mod impacted_checks;
mod json_assets;
pub mod lockfile_changes;
pub mod package_manifest_changes;
pub mod plan;
pub mod plan_output;
pub mod prepared_plan;
mod reverse_query_impact;
mod search_strength;
mod setup_candidates;
mod storage_candidates;
pub mod swift_manifest_changes;
pub mod swift_resolved_changes;
pub mod targets;
pub(crate) mod task_inputs;
pub mod why;

mod plan_finish;
mod plan_incompleteness;
mod plan_inventory;
mod python_warnings;
pub(crate) mod queue_globs;
pub(crate) mod stderr_warnings;
mod storage_dependents;
pub(crate) mod unread_markdown;
pub(crate) mod unresolved_config;
pub use plan_incompleteness::{PlanIncompleteness, PlanIncompletenessKind};
pub use plan_inventory::{
    PlanInventory, PlanInventoryProject, PlanInventoryScope, PlanInventorySources,
};

pub use args::TestsArgs;
pub use args::*;

mod plan_types;
pub use plan_types::*;

pub use crate::playwright::plan_warnings::{
    push_edge_warning, push_resource_diagnostics, push_unique_warnings,
    untraceable_package_dependency_warning, via_details_from_edges, warning_key, WarningKey,
};

pub fn run(args: TestsArgs) -> Result<ExitCode> {
    match args.command {
        TestsCommand::Plan(sub_args) => plan::run(*sub_args),
        TestsCommand::Targets(sub_args) => targets::run(sub_args),
        TestsCommand::Impact(sub_args) => impact::run(sub_args),
        TestsCommand::Why(sub_args) => why::run(sub_args),
        TestsCommand::Comment(sub_args) => comment::run(sub_args),
        TestsCommand::Graph(sub_args) => graph::run(sub_args),
        TestsCommand::Audit(sub_args) => audit::run(sub_args),
    }
}

const _: fn(TestsArgs) -> Result<ExitCode> = run;
pub(crate) use reverse_query_impact::run_reverse_query_test_impact;

pub(crate) use impact_graph::{
    build_test_impact_graph, build_test_impact_graph_for_reverse_query_with_prepared,
    ReverseQueryImpactRequest,
};

#[cfg(all(test, any(nm_shard_all, nm_shard_1)))]
#[path = "mod_serde_tests.rs"]
mod serde_tests;
