extern crate self as no_mistakes;
extern crate self as no_mistakes_core;

ctor::declarative::ctor! {
    // SAFETY: The constructor only installs an immutable table of function pointers.
    #[ctor(unsafe)]
    fn register_react_analysis() {
        codebase::ts_source::facts::react_analysis::register(
            &react_analysis_registration::REACT_HOOKS,
        );
    }
}

pub mod ast;
#[doc(hidden)]
mod baseline_file_io;
#[cfg(feature = "test-instrumentation")]
#[doc(hidden)]
pub mod benchmark_support;
pub mod changes;
mod check;
#[doc(hidden)]
pub mod check_discovery;
#[doc(hidden)]
pub mod check_parallel;
pub mod check_ratchet;
pub mod check_runner;
#[doc(hidden)]
pub mod check_tasks;
pub mod ci;
pub mod cli;
#[doc(hidden)]
pub mod cli_entry;
pub mod codebase;
#[path = "main/common_graph_args.rs"]
mod common_graph_args;
pub mod config;
mod config_cmd;
mod data_pw;
pub mod data_pw_query;
pub mod diagnostics;
#[doc(hidden)]
pub mod dynamodb;
pub(crate) mod edge_index;
mod effect_provenance;
mod effects;
pub mod effects_query;
pub mod fetch;
#[doc(hidden)]
pub mod fetches;
mod flow;
pub mod flow_query;
#[doc(hidden)]
pub mod fx;
mod human_findings;
mod infra;
mod lockfile;
mod postgres;
#[path = "main/query_render.rs"]
mod query_render;
mod queues;
mod react;
mod registry_extension;
mod rsc_callers;
mod server;
mod swift;
pub use tests::impacted_checks;
pub mod import_shape;
pub mod imports;
pub mod integration_tests;
pub use no_mistakes_invocation as invocation;
pub mod perf_trace;
pub mod playwright;
pub mod queue;
mod queue_analysis_hooks;
pub mod react_traits;
pub mod registry_extension_query;
pub mod routes;
pub mod rsc_callers_query;
pub mod server_routes;
pub mod skills;
pub mod swift_api;
pub mod terraform_api;
#[cfg(any(test, feature = "test-support"))]
#[doc(hidden)]
pub mod test_support;
mod testing_analysis_registration;
#[doc(hidden)]
pub mod tests;
pub mod text;
pub use ci::{run as ci_run, CiArgs};
pub use impacted_checks::{run as impacted_checks_run, ImpactedChecksArgs};
pub use tests::audit::{
    audit_test_selection, TestAuditExecutionEvidence, TestAuditObservation,
    TestAuditObservationsArtifact, TestAuditPlanArtifact, TestAuditProvenance, TestAuditReport,
    TestAuditSelectionEvidence, TestAuditSymbol,
};
pub use tests::{
    run as tests_run, Confidence, GroupedExecutionTarget, ImpactEdgeDetail, ImpactReason,
    PlanInventory, PlanInventoryProject, PlanInventoryScope, PlanInventorySources,
    ResourceCallSite, SelectedTest, TestPlan, TestPlanGroupResult, TestsArgs, Warning,
};

pub mod postgres_catalog;
pub mod postgres_lock_inventory;

mod config_validation_registration;
mod package_analysis_registration;
mod postgres_analysis_registration;
mod postgres_engine_hooks;
mod react_analysis_registration;
mod ts_analysis_hooks;

ctor::declarative::ctor! {
    // SAFETY: Registration stores a reference to an immutable static hooks table through OnceLock.
    #[ctor(unsafe)]
    fn register_ts_analysis() {
        ts_analysis_hooks::ensure_registered();
        postgres_engine_hooks::ensure_registered();
    }
}

ctor::declarative::ctor! {
    // SAFETY: Registration stores a reference to a static table through OnceLock.
    #[ctor(unsafe)]
    fn register_queue_analysis() {
        queue_analysis_hooks::register(&queue::analysis_hooks::HOOKS);
    }
}

ctor::declarative::ctor! {
    // SAFETY: Registration stores a reference to a static table through OnceLock.
    #[ctor(unsafe)]
    fn register_playwright_analysis() {
        codebase::playwright_hooks::register(&playwright::prepared_facts::HOOKS);
    }
}

static RULE_ANALYSIS_HOOKS: codebase::rule_analysis_hooks::Hooks =
    codebase::rule_analysis_hooks::Hooks {
        prepare_requested_rule_config:
            codebase::rules::analysis_policy::prepare_requested_rule_config,
        collect_csp_allowed_origins: codebase::rules::csp_allowed_origins::collect_for_plan_opaque,
        collect_lint_suppressions: codebase::rules::forbidden_lint_suppressions::collect_opaque,
        lint_suppression_required_files:
            codebase::rules::forbidden_lint_suppressions::required_files,
    };

ctor::declarative::ctor! {
    // SAFETY: Registration stores a reference to a static table through OnceLock.
    #[ctor(unsafe)]
    fn register_rule_analysis() {
        codebase::rule_analysis_hooks::register(&RULE_ANALYSIS_HOOKS);
        config::v2::register_validation_hooks(&config_validation_registration::CONFIG_VALIDATION_HOOKS);
    }
}
