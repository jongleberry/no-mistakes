use super::super::CheckCommand;
use crate::tests::TestPlan;
use no_mistakes_impacted_checks::{SelectedTestTarget, TestTarget};

pub(super) fn append_test_checks(checks: &mut Vec<CheckCommand>, plan: &TestPlan) {
    let targets = plan.selected_tests.iter().flat_map(|test| {
        test.targets.iter().map(move |target| SelectedTestTarget {
            test_file: &test.test_file,
            target: TestTarget {
                runner: &target.runner,
                config: target.config.as_deref(),
                project: target.project.as_deref(),
                base_command: &target.base_command,
                runner_args: &target.runner_args,
            },
        })
    });
    no_mistakes_impacted_checks::append_test_checks(checks, targets);
}
