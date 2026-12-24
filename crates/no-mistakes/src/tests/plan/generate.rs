pub fn generate_plan(args: &PlanArgs) -> Result<TestPlan> {
    generate_plan_and_request(args).map(|(plan, _)| plan)
}

/// The plan, and the analysis it came from. The caller decides when to free it.
fn generate_plan_and_request(
    args: &PlanArgs,
) -> Result<(TestPlan, super::prepared_plan::PreparedTestPlanRequest)> {
    no_mistakes::ast::with_request_parse_cache(|| {
        let prepared = super::prepared_plan::PreparedTestPlanRequest::prepare(args)?;
        let plan = generate_plan_with_prepared(prepared.args(), &prepared, None)?;
        Ok((plan, prepared))
    })
}
