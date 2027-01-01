use anyhow::Result;
use std::process::ExitCode;

mod warning_files;
#[doc(hidden)]
pub use warning_files::WarningFiles;
pub mod args;
#[doc(hidden)]
pub mod comment_render;
#[doc(hidden)]
pub mod hooks;
mod impacted_checks_args;
#[doc(hidden)]
pub mod lockfile_changes;
pub mod plan;
#[doc(hidden)]
pub mod plan_config;
pub mod prepared_plan;
#[doc(hidden)]
#[path = "targets/commands.rs"]
pub mod targets_commands;
#[doc(hidden)]
#[path = "targets/directory.rs"]
pub mod targets_directory;

pub mod plan_finish;
mod plan_incompleteness;
mod plan_inventory;
pub use plan_incompleteness::{PlanIncompleteness, PlanIncompletenessKind};
pub use plan_inventory::{
    PlanInventory, PlanInventoryProject, PlanInventoryScope, PlanInventorySources,
};

pub use args::TestsArgs;
pub use args::*;
pub use impacted_checks_args::ImpactedChecksArgs;

#[doc(hidden)]
pub mod plan_types;
pub use plan_types::*;

pub use crate::playwright::plan_warnings::{
    group_dynamic_resource_warnings, push_edge_warning, push_resource_diagnostics,
    push_resource_diagnostics_for_framework, push_unique_warnings,
    untraceable_package_dependency_warning, via_details_from_edges, warning_key, WarningKey,
};

pub fn run(args: TestsArgs) -> Result<ExitCode> {
    match args.command {
        TestsCommand::Plan(sub_args) => (hooks::installed().run_plan)(*sub_args),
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

#[cfg(all(test, any(nm_shard_all, nm_shard_1)))]
#[path = "mod_serde_tests.rs"]
mod serde_tests;
