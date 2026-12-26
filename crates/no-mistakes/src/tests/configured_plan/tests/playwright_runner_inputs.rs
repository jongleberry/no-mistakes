use super::{vitest_setup_args, TestFramework};
use std::path::PathBuf;

fn assert_selection(fixture: &str, changed: &str, expected: &str) {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/test-plan")
        .join(fixture)
        .canonicalize()
        .unwrap();
    let mut args = vitest_setup_args(root, vec![changed.into()]);
    args.framework = Some(TestFramework::Playwright);
    let plan = crate::tests::plan::generate_plan(&args).unwrap();
    assert_eq!(plan.selected_tests.len(), 1, "{changed}: {plan:?}");
    assert_eq!(
        plan.selected_tests[0].test_file, expected,
        "{changed}: {plan:?}"
    );
    assert!(!plan.fallback_triggered, "{changed}: {plan:?}");
}

#[test]
fn playwright_config_and_global_setup_select_only_owned_tests() {
    for (fixture, changed) in [
        ("playwright-runner-inputs", "cove/setup.ts"),
        ("playwright-config-change", "cove/playwright.config.ts"),
        ("playwright-runner-inputs-clean", "cove/setup.ts"),
        (
            "playwright-runner-inputs-clean",
            "cove/playwright.config.ts",
        ),
    ] {
        assert_selection(fixture, changed, "cove/e2e/bay.spec.ts");
    }
}

#[test]
fn playwright_setup_arrays_and_global_teardown_have_the_same_owner() {
    for changed in ["ridge/first.ts", "ridge/last.ts", "ridge/after.ts"] {
        assert_selection(
            "playwright-runner-inputs-clean",
            changed,
            "ridge/e2e/peak.spec.ts",
        );
    }
}
