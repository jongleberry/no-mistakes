pub fn generate_plan(args: &PlanArgs) -> Result<TestPlan> {
    generate_plan_with_threshold(args, FullSuiteThreshold::default())
}

#[cfg(test)]
pub(crate) fn detailed_plan(args: &PlanArgs) -> Result<TestPlan> {
    generate_plan_with_threshold(args, FullSuiteThreshold::Off)
}

pub fn generate_plan_with_threshold(
    args: &PlanArgs,
    threshold: FullSuiteThreshold,
) -> Result<TestPlan> {
    generate_plan_and_request(args, threshold).map(|(plan, _)| plan)
}

/// The plan, and the analysis it came from. The caller decides when to free it.
fn generate_plan_and_request(
    args: &PlanArgs,
    threshold: FullSuiteThreshold,
) -> Result<(TestPlan, super::prepared_plan::PreparedTestPlanRequest)> {
    no_mistakes::ast::with_request_parse_cache(|| {
        let mut prepared = super::prepared_plan::PreparedTestPlanRequest::prepare(args)?;
        prepared.output.threshold = Some(threshold);
        let plan = generate_plan_with_prepared(prepared.args(), &prepared, None)?;
        Ok((plan, prepared))
    })
}
