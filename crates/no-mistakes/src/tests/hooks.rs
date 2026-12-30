use super::{AuditArgs, CommentArgs, GraphArgs, ImpactedChecksArgs, TargetsArgs, WhyArgs};
use anyhow::Result;
use std::process::ExitCode;
use std::sync::OnceLock;

/// CLI dispatch hooks implemented by `no-mistakes-test-plan` and installed by `no-mistakes`.
pub struct TestPlanCliHooks {
    pub run_impacted_checks: fn(ImpactedChecksArgs) -> Result<ExitCode>,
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
