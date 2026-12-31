use anyhow::Result;
use no_mistakes_core::tests::prepared_plan::PreparedTestPlanRequest;
use no_mistakes_core::tests::{PlanArgs, TestPlan};
use std::collections::HashSet;

pub(super) fn account_selections<'a>(
    args: &PlanArgs,
    prepared: &'a PreparedTestPlanRequest,
    plan: &'a TestPlan,
    accounted: &mut HashSet<&'a String>,
) -> Result<()> {
    for test in &plan.selected_tests {
        accounted.insert(&test.test_file);
        accounted.extend(test.reasons.iter().map(|reason| &reason.changed_file));
    }
    super::super::warnings::account_lockfile_gaps(plan, accounted);
    if args.framework == Some(no_mistakes_core::tests::TestFramework::Php)
        && prepared.graph_is_initialized()
    {
        let incomplete = super::super::symfony::incomplete_services(prepared.graph()?, prepared);
        accounted.retain(|file| !incomplete.contains(*file));
    }
    for (alias, target) in &prepared.collected.manual_aliases {
        if accounted.contains(target) {
            accounted.insert(alias);
        }
    }
    Ok(())
}
