use super::super::CheckCommand;
use no_mistakes_core::tests::TestPlan;

pub(super) fn append_test_checks(checks: &mut Vec<CheckCommand>, plan: &TestPlan) {
    no_mistakes_impacted_checks::append_test_checks(checks, plan.execution_rows());
}
