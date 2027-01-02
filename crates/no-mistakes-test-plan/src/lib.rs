//! Test planning, impacted checks, and test-plan reporting above `no-mistakes-core`.

#[cfg(test)]
#[path = "test_support/allocations.rs"]
mod allocations;

pub mod audit;
pub mod changed_files;
pub mod comment;
pub mod config_invalidation;
pub mod configured_plan;
pub mod configured_plan_candidates;
pub mod diff_parser;
pub mod dotnet_dependency_changes;
#[doc(hidden)]
pub mod entrypoint_diagnostics;
pub mod git_diff;
pub mod graph;
pub mod impact;
pub mod impact_graph;
pub mod impacted_checks;
pub mod json_assets;
pub mod lockfile_changes;
pub mod package_manifest_changes;
pub mod plan;
pub mod plan_output;
pub mod prepared_plan;
pub mod python_warnings;
#[doc(hidden)]
pub mod queue_globs;
mod reverse_query_impact;
mod runner_presence;
pub mod search_strength;
pub mod setup_candidates;
pub mod stderr_warnings;
pub mod storage_candidates;
pub mod storage_dependents;
pub mod swift_manifest_changes;
pub mod swift_resolved_changes;
pub mod targets;
#[doc(hidden)]
pub mod task_inputs;
#[doc(hidden)]
pub mod timing;
#[doc(hidden)]
pub mod unread_markdown;
pub mod unresolved_config;
pub mod why;

/// Registered CLI dispatch hooks wired by the `no-mistakes` facade.
pub static CLI_HOOKS: no_mistakes_core::tests::hooks::TestPlanCliHooks =
    no_mistakes_core::tests::hooks::TestPlanCliHooks {
        run_impacted_checks: impacted_checks::run,
        run_plan: plan::run,
        run_impact: impact::run,
        run_reverse_query_test_impact: reverse_query_impact::run_reverse_query_test_impact,
        run_why: why::run,
        run_comment: comment::run,
        run_graph: graph::run,
        run_targets: targets::run,
        run_audit: audit::run,
    };
