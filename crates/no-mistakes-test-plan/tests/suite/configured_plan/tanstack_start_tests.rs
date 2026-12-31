// no-mistakes-disable-file test-correspondence: end-to-end Vitest and Playwright plan selection for TanStack Start server routes
use super::tests::vitest_setup_args;
use no_mistakes_core::tests::TestFramework;
use std::path::PathBuf;

fn fixture_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/test-plan/tanstack-start-server-routes")
        .canonicalize()
        .unwrap()
}

fn run_plan(framework: TestFramework, changed: &str) -> no_mistakes_core::tests::TestPlan {
    let mut args = vitest_setup_args(fixture_root(), vec![changed.into()]);
    args.framework = Some(framework);
    no_mistakes_test_plan::plan::detailed_plan(&args).unwrap()
}

fn selected_files(plan: &no_mistakes_core::tests::TestPlan) -> Vec<&str> {
    plan.selected_tests
        .iter()
        .map(|entry| entry.test_file.as_str())
        .collect()
}

#[test]
fn tanstack_start_route_change_selects_vitest_fetch_and_playwright_request_tests() {
    let vitest = run_plan(TestFramework::Vitest, "src/routes/api/items.$id.ts");
    assert!(!vitest.fallback_triggered, "{vitest:?}");
    let vitest_files = selected_files(&vitest);
    assert!(
        vitest_files.contains(&"src/client.test.ts"),
        "expected src/client.test.ts in {vitest_files:?}"
    );
    assert!(
        !vitest_files.contains(&"src/unrelated.test.ts"),
        "unexpected unrelated test in {vitest_files:?}"
    );

    let playwright = run_plan(TestFramework::Playwright, "src/routes/api/items.$id.ts");
    assert!(!playwright.fallback_triggered, "{playwright:?}");
    let pw_files = selected_files(&playwright);
    assert!(pw_files.contains(&"e2e/local.spec.ts"));
    assert!(
        pw_files.contains(&"e2e/items.spec.ts"),
        "expected e2e/items.spec.ts in {pw_files:?}"
    );
    assert!(
        !pw_files.contains(&"e2e/health.spec.ts"),
        "unexpected health spec in {pw_files:?}"
    );

    let unrelated_vitest = run_plan(TestFramework::Vitest, "src/unrelated.ts");
    assert!(!unrelated_vitest.fallback_triggered, "{unrelated_vitest:?}");
    assert_eq!(
        selected_files(&unrelated_vitest),
        vec!["src/unrelated.test.ts"]
    );

    let unrelated_pw = run_plan(TestFramework::Playwright, "src/unrelated.ts");
    assert!(!unrelated_pw.fallback_triggered, "{unrelated_pw:?}");
    assert!(
        selected_files(&unrelated_pw).is_empty(),
        "expected no Playwright tests for unrelated change: {:?}",
        selected_files(&unrelated_pw)
    );
}

#[test]
fn playwright_request_calls_select_specs_for_express_routes_without_local_shadow_false_positives() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/test-plan/playwright-request-express")
        .canonicalize()
        .unwrap();
    let mut args = vitest_setup_args(root, vec!["src/server/orders.ts".into()]);
    args.framework = Some(TestFramework::Playwright);
    let plan = no_mistakes_test_plan::plan::generate_plan(&args).unwrap();
    assert!(!plan.fallback_triggered, "{plan:?}");
    let files = selected_files(&plan);
    assert_eq!(
        files,
        vec!["e2e/before-all.spec.ts", "e2e/orders.spec.ts"],
        "{plan:?}"
    );
}

#[test]
fn tanstack_start_follows_fixture_imports_and_warns_on_computed_requests() {
    let plan = run_plan(TestFramework::Playwright, "src/routes/api/items.$id.ts");
    assert!(!plan.fallback_triggered, "{plan:?}");
    assert_eq!(
        selected_files(&plan),
        vec![
            "e2e/items.spec.ts",
            "e2e/local.spec.ts",
            "e2e/matching.spec.ts",
            "e2e/nested.spec.ts"
        ],
        "{plan:?}"
    );
    assert!(
        plan.warnings.iter().any(|w| w.file == "e2e/computed.ts"
            && w.r#type == "playwright-backend-unreachable"
            && w.line == Some(5)),
        "{:?}",
        plan.warnings
    );
    let plan = run_plan(TestFramework::Playwright, "src/routes/api/unknown.ts");
    assert!(plan
        .warnings
        .iter()
        .any(|w| w.file == "src/routes/api/unknown.ts"));
    assert!(selected_files(&plan).contains(&"e2e/items.spec.ts"));
}
