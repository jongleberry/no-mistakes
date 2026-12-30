use super::tests::vitest_setup_args;
use no_mistakes_core::config::v2::schema::TestPlanLimit;
use no_mistakes_core::tests::configured_plan::group_selection::effective_limit;
use no_mistakes_core::tests::{PlanFormat, TestPlanGroupResult};
use no_mistakes_core::tests::{TestFramework, TestPlan};
use no_mistakes_test_plan::{plan::detailed_plan, plan_output};
use std::path::PathBuf;

fn plan(environment: &str) -> TestPlan {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/test-plan/group-truncation")
        .canonicalize()
        .unwrap();
    let mut args = vitest_setup_args(root.clone(), vec![root.join("src/Clock.cs")]);
    args.framework = Some(TestFramework::Dotnet);
    args.environment = environment.to_owned();
    detailed_plan(&args).unwrap()
}

#[test]
fn percent_limit_warns_about_eligible_tests_only() {
    let plan = plan("pre-push");
    assert!(!plan.fallback_triggered);
    assert_eq!(plan.groups[0].selected, ["tests/FirstTests.cs"]);
    let json = serde_json::to_value(&plan.groups[0]).unwrap();
    assert_eq!(json["truncated"], true);
    assert_eq!(json["selected_count"], 1);
    assert_eq!(json["candidate_count"], 2);
    assert_eq!(
        serde_json::from_value::<TestPlanGroupResult>(json).unwrap(),
        plan.groups[0]
    );
    insta::assert_snapshot!(plan_output::render(&plan, PlanFormat::Explain, "tests plan").unwrap());
}

#[test]
fn exact_fit_with_unrelated_test_is_complete_and_reads_legacy_json() {
    let plan = plan("exact");
    let group = &plan.groups[0];
    assert_eq!(group.selected.len(), 2);
    assert_eq!(group.remaining, 1);
    assert!(plan.warnings.is_empty());
    let json = serde_json::to_value(group).unwrap();
    for key in ["truncated", "selected_count", "candidate_count"] {
        assert!(json.get(key).is_none());
    }
    assert_eq!(
        &serde_json::from_value::<TestPlanGroupResult>(json).unwrap(),
        group
    );
}

#[test]
fn exhausted_global_limit_reports_zero_picks() {
    let plan = plan("exhausted");
    let cut = plan.groups[0].truncation.as_ref().unwrap();
    assert_eq!((cut.selected_count, cut.candidate_count), (0, 2));
    assert_eq!(plan.warnings[0].r#type, "test-plan-group-truncated");
    assert!(plan.selected_tests.is_empty());
}

#[test]
fn plan_budget_can_bind_before_the_group_cap() {
    let cap = TestPlanLimit {
        files: Some(3),
        percent: None,
    };
    assert_eq!(effective_limit(Some(&cap), 10, 2, true), Some(2));
    assert_eq!(effective_limit(None, 10, 0, true), Some(0));
    assert_eq!(effective_limit(None, 10, 8, false), None);
}
