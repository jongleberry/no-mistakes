use no_mistakes_core::tests::configured_plan::framework_name;
use no_mistakes_core::tests::prepared_plan::PreparedTestPlanRequest;
use no_mistakes_core::tests::{PlanArgs, TestPlan, Warning};

pub(super) fn apply(args: &PlanArgs, prepared: &PreparedTestPlanRequest, plan: &mut TestPlan) {
    let Some(framework) = args.framework else {
        return;
    };
    if !plan.selected_tests.is_empty() {
        return;
    }
    let configured = crate::runner_presence::configured_test_frameworks(
        &prepared.root,
        &prepared.config,
        prepared.root_visible_paths(),
    );
    if configured.is_empty() || configured.contains(&framework) {
        return;
    }
    let requested = framework_name(framework);
    let configured_names = configured
        .iter()
        .map(|runner| format!("`{}`", framework_name(*runner)))
        .collect::<Vec<_>>()
        .join(", ");
    plan.warnings.push(Warning {
        r#type: "unconfigured-test-runner".into(),
        file: format!("tests.{requested}"),
        line: None,
        message: format!(
            "`tests plan {requested}` requests the unconfigured runner `{requested}`; configured runners: {configured_names}. Configure `tests.{requested}` or choose a configured runner."
        ),
    });
}
