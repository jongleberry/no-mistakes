//! Test planning, impacted checks, and test-plan reporting above `no-mistakes-core`.

pub mod audit;
pub mod comment;
pub mod graph;
pub mod impacted_checks;
pub mod targets;
pub mod why;

/// Registered CLI dispatch hooks wired by the `no-mistakes` facade.
pub static CLI_HOOKS: no_mistakes_core::tests::hooks::TestPlanCliHooks =
    no_mistakes_core::tests::hooks::TestPlanCliHooks {
        run_impacted_checks: impacted_checks::run,
        run_why: why::run,
        run_comment: comment::run,
        run_graph: graph::run,
        run_targets: targets::run,
        run_audit: audit::run,
    };
