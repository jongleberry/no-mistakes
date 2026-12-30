pub fn generate_plan(args: &PlanArgs) -> Result<TestPlan> {
    generate_plan_with_threshold(args, FullSuiteThreshold::default())
}

#[cfg(any(test, feature = "test-support"))]
#[doc(hidden)]
pub fn detailed_plan(args: &PlanArgs) -> Result<TestPlan> {
    generate_plan_with_threshold(args, FullSuiteThreshold::Off)
}

pub fn generate_plan_with_threshold(
    args: &PlanArgs,
    threshold: FullSuiteThreshold,
) -> Result<TestPlan> {
    generate_plan_and_request(args, threshold, None).map(|(plan, _)| plan)
}

pub fn generate_plan_with_report_size(
    args: &PlanArgs,
    threshold: FullSuiteThreshold,
    report_size_limit: size::ReportSizeLimit,
) -> Result<TestPlan> {
    generate_plan_and_request(
        args,
        threshold,
        Some(size::ReportSizePolicy::node(report_size_limit)),
    )
    .map(|(plan, _)| plan)
}

/// The plan, and the analysis it came from. The caller decides when to free it.
fn generate_plan_and_request(
    args: &PlanArgs,
    threshold: FullSuiteThreshold,
    report_size: Option<size::ReportSizePolicy>,
) -> Result<(
    TestPlan,
    no_mistakes_core::tests::prepared_plan::PreparedTestPlanRequest,
)> {
    no_mistakes_core::ast::with_request_parse_cache(|| {
        let mut prepared =
            no_mistakes_core::tests::prepared_plan::PreparedTestPlanRequest::prepare(args)?;
        prepared.output.threshold = Some(threshold);
        prepared.output.report_size = report_size;
        let plan = generate_plan_with_prepared(prepared.args(), &prepared, None)?;
        Ok((plan, prepared))
    })
}
