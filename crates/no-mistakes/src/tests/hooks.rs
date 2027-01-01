use super::{
    AuditArgs, CommentArgs, GraphArgs, ImpactArgs, ImpactedChecksArgs, PlanCommand, TargetsArgs,
    WhyArgs,
};
use crate::codebase::testing_analysis::ReverseQueryTestImpactInput;
use crate::codebase::ts_source::facts::TsFactMap;
use anyhow::Result;
use std::process::ExitCode;
use std::sync::OnceLock;

/// CLI dispatch hooks implemented by `no-mistakes-test-plan` and installed by `no-mistakes`.
pub struct TestPlanCliHooks {
    pub run_impacted_checks: fn(ImpactedChecksArgs) -> Result<ExitCode>,
    pub run_plan: fn(PlanCommand) -> Result<ExitCode>,
    pub run_impact: fn(ImpactArgs) -> Result<ExitCode>,
    pub run_reverse_query_test_impact:
        fn(ReverseQueryTestImpactInput<'_>) -> Result<(Vec<String>, TsFactMap)>,
    pub run_why: fn(WhyArgs) -> Result<ExitCode>,
    pub run_comment: fn(CommentArgs) -> Result<ExitCode>,
    pub run_graph: fn(GraphArgs) -> Result<ExitCode>,
    pub run_targets: fn(TargetsArgs) -> Result<ExitCode>,
    pub run_audit: fn(AuditArgs) -> Result<ExitCode>,
}

static HOOKS: OnceLock<&'static TestPlanCliHooks> = OnceLock::new();

pub fn install(hooks: &'static TestPlanCliHooks) {
    HOOKS.get_or_init(|| hooks);
}

pub(crate) fn installed() -> &'static TestPlanCliHooks {
    HOOKS.get().expect(
        "no test-plan CLI hooks installed: depend on no-mistakes instead of no-mistakes-core",
    )
}
