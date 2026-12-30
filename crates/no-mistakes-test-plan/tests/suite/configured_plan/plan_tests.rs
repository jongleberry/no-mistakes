// no-mistakes-disable-file test-correspondence: end-to-end Playwright runner cases spanning configured plan selection and setup fallback
use super::vitest_setup_args;
use no_mistakes_core::tests::TestFramework;
use std::path::PathBuf;

fn assert_selection(fixture: &str, changed: &str, expected: &str) {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/test-plan")
        .join(fixture)
        .canonicalize()
        .unwrap();
    let mut args = vitest_setup_args(root, vec![changed.into()]);
    args.framework = Some(TestFramework::Playwright);
    let plan = no_mistakes_core::tests::plan::generate_plan(&args).unwrap();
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

#[test]
fn playwright_missing_hooks_trigger_only_the_owning_project() {
    for (fixture, removed, expected, field) in [
        (
            "playwright-deleted-setup",
            "cove/setup.ts",
            "cove/e2e/bay.spec.ts",
            "globalSetup",
        ),
        (
            "playwright-deleted-teardown",
            "ridge/after.ts",
            "ridge/e2e/peak.spec.ts",
            "globalTeardown",
        ),
    ] {
        let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../fixtures/test-plan")
            .join(fixture)
            .canonicalize()
            .unwrap();
        let mut args = vitest_setup_args(root, Vec::new());
        args.framework = Some(TestFramework::Playwright);
        args.diff_content = Some(format!(
            "diff --git a/{removed} b/{removed}\n--- a/{removed}\n+++ /dev/null\n@@ -1 +0,0 @@\n-export default function hook() {{}}\n"
        ));
        let plan = no_mistakes_core::tests::plan::generate_plan(&args).unwrap();
        assert!(plan.fallback_triggered, "{fixture}: {plan:?}");
        assert!(plan
            .fallback_reason
            .as_deref()
            .unwrap()
            .contains("Playwright"));
        assert!(
            plan.warnings
                .iter()
                .any(|w| w.r#type == "playwright-setup-unresolved" && w.message.contains(field)),
            "{fixture}: {plan:?}"
        );
        assert_eq!(plan.selected_tests.len(), 1, "{fixture}: {plan:?}");
        assert_eq!(plan.selected_tests[0].test_file, expected);
    }
}

#[test]
fn reassigned_playwright_global_setup_and_teardown_preserve_recall_without_edges() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/test-plan/playwright-reassigned-setup")
        .canonicalize()
        .unwrap();
    for (changed, expected_test) in [
        ("harbor/stale-setup.ts", "harbor/e2e/dock.spec.ts"),
        ("harbor/stale-teardown.ts", "harbor/e2e/dock.spec.ts"),
        ("pier/stale-hook.ts", "pier/e2e/ferry.spec.ts"),
        ("dock/stale-spread.ts", "dock/e2e/berth.spec.ts"),
        ("shared/ext-setup.ts", "nest/e2e/owl.spec.ts"),
        ("shared/ext-setup-ci.ts", "nest/e2e/owl.spec.ts"),
        ("shared/ext-alias.ts", "nest/e2e/owl.spec.ts"),
        ("shared/ext-helper.ts", "nest/e2e/owl.spec.ts"),
        ("shared/ext-spread-base.ts", "spread-nest/e2e/heron.spec.ts"),
        ("shared/ext-spread-ci.ts", "spread-nest/e2e/heron.spec.ts"),
    ] {
        let mut args = vitest_setup_args(root.clone(), vec![changed.into()]);
        args.framework = Some(TestFramework::Playwright);
        let plan = no_mistakes_core::tests::plan::generate_plan(&args).unwrap();
        assert!(
            plan.selected_tests
                .iter()
                .any(|t| t.test_file == expected_test),
            "{changed}: {plan:?}"
        );
        assert!(plan.fallback_triggered, "{changed}: {plan:?}");
        assert!(
            plan.warnings
                .iter()
                .any(|w| w.message.contains("could not be resolved statically")),
            "{changed}: {plan:?}"
        );
    }
    for clean in ["cove/active-setup.ts", "cove/shadowed-setup.ts"] {
        let mut args = vitest_setup_args(root.clone(), vec![clean.into()]);
        args.framework = Some(TestFramework::Playwright);
        let plan = no_mistakes_core::tests::plan::generate_plan(&args).unwrap();
        assert_eq!(plan.selected_tests.len(), 1, "{clean}: {plan:?}");
        assert_eq!(plan.selected_tests[0].test_file, "cove/e2e/bay.spec.ts");
        assert_eq!(
            plan.selected_tests[0].reasons[0].via,
            ["resource"],
            "{clean}: {plan:?}"
        );
        assert!(
            plan.warnings.iter().all(|w| !w.file.starts_with("cove/")),
            "{clean}: {plan:?}"
        );
    }
}
