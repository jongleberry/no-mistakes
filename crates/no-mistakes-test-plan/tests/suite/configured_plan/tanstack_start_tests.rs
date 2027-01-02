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

fn run_fixture_plan(fixture: &str, changed: &str) -> no_mistakes_core::tests::TestPlan {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/test-plan")
        .join(fixture)
        .canonicalize()
        .unwrap();
    let mut args = vitest_setup_args(root, vec![changed.into()]);
    args.framework = Some(TestFramework::Playwright);
    no_mistakes_test_plan::plan::detailed_plan(&args).unwrap()
}

fn unreachable_warnings(plan: &no_mistakes_core::tests::TestPlan) -> Vec<(&str, Option<u32>)> {
    let mut warnings: Vec<_> = plan
        .warnings
        .iter()
        .filter(|w| w.r#type == "playwright-backend-unreachable" && w.line.is_some())
        .map(|w| (w.file.as_str(), w.line))
        .collect();
    warnings.sort();
    warnings
}

#[test]
fn playwright_request_forms_warn_or_link_and_verify_imported_tests() {
    let plan = run_fixture_plan("playwright-request-forms", "src/routes/api/items.$id.ts");
    assert!(!plan.fallback_triggered, "{plan:?}");
    assert_eq!(
        selected_files(&plan),
        vec![
            "e2e/admin-test.spec.ts",
            "e2e/base-url-fixture.spec.ts",
            "e2e/fetch-static.spec.ts",
            "e2e/namespace.spec.ts",
            "e2e/verified-import.spec.ts",
        ],
        "{plan:?}"
    );
    assert_eq!(
        unreachable_warnings(&plan),
        vec![
            ("e2e/computed-method.spec.ts", Some(5)),
            ("e2e/computed-method.spec.ts", Some(6)),
            ("e2e/context.spec.ts", Some(5)),
            ("e2e/context.spec.ts", Some(6)),
            ("e2e/context.spec.ts", Some(7)),
            ("e2e/fetch-dynamic.spec.ts", Some(4)),
            ("e2e/leading-interpolation.spec.ts", Some(4)),
            ("e2e/relative-no-base.spec.ts", Some(4)),
            ("e2e/unresolved.spec.ts", Some(4)),
        ],
        "{:?}",
        plan.warnings
    );
}

#[test]
fn playwright_request_uses_readable_base_url_for_relative_and_same_origin_urls() {
    let plan = run_fixture_plan("playwright-request-base-url", "src/routes/api/items.$id.ts");
    assert!(!plan.fallback_triggered, "{plan:?}");
    assert_eq!(
        selected_files(&plan),
        vec![
            "e2e/context-assigned.spec.ts",
            "e2e/context-hook.spec.ts",
            "e2e/context-inherited.spec.ts",
            "e2e/context-local.spec.ts",
            "e2e/fetch-relative.spec.ts",
            "e2e/relative-with-base.spec.ts",
            "e2e/same-origin-absolute.spec.ts",
            "e2e/same-origin-protocol-relative-template.spec.ts",
            "e2e/same-origin-protocol-relative.spec.ts",
        ],
        "{plan:?}"
    );
    assert_eq!(
        unreachable_warnings(&plan),
        vec![
            ("e2e/context-dynamic.spec.ts", Some(5)),
            ("e2e/leading-interpolation.spec.ts", Some(4))
        ],
        "{:?}",
        plan.warnings
    );
}

#[test]
fn playwright_request_warns_on_relative_url_when_base_url_is_unreadable() {
    let plan = run_fixture_plan(
        "playwright-request-unreadable-base-url",
        "src/routes/api/items.$id.ts",
    );
    assert!(!plan.fallback_triggered, "{plan:?}");
    assert!(selected_files(&plan).is_empty(), "{plan:?}");
    assert_eq!(
        unreachable_warnings(&plan),
        vec![
            ("e2e/base-url-fixture.spec.ts", Some(4)),
            ("e2e/external-unreadable-base.spec.ts", Some(4)),
            ("e2e/localhost-unreadable-base.spec.ts", Some(4)),
            ("e2e/relative-unreadable-base.spec.ts", Some(4)),
        ],
        "{:?}",
        plan.warnings
    );
}

#[test]
fn playwright_request_default_scan_includes_javascript_and_commonjs() {
    let plan = run_fixture_plan("playwright-request-extensions", "src/routes/api/items.ts");
    assert!(!plan.fallback_triggered, "{plan:?}");
    let mut selected = selected_files(&plan);
    selected.sort_unstable();
    assert_eq!(
        selected,
        [
            "e2e/fetch.spec.js",
            "e2e/items.spec.cjs",
            "e2e/items.spec.cts",
            "e2e/items.spec.js",
            "e2e/items.spec.jsx",
            "e2e/items.spec.mjs",
        ],
        "{plan:?}"
    );
}

#[test]
fn playwright_request_failed_config_names_config_at_request_line() {
    let plan = run_fixture_plan(
        "playwright-request-failed-config",
        "src/routes/api/items.ts",
    );
    assert!(selected_files(&plan).is_empty(), "{plan:?}");
    assert_eq!(
        unreachable_warnings(&plan),
        [("e2e/items.spec.ts", Some(4))]
    );
    assert!(plan.warnings.iter().any(|warning| {
        warning.file == "e2e/items.spec.ts"
            && warning.message.contains("playwright.config.ts")
            && warning.message.contains("baseURL")
    }));
}

#[test]
fn playwright_request_mixed_ownership_warns_only_for_the_affected_origin() {
    let plan = run_fixture_plan("playwright-request-mixed", "src/routes/api/items.ts");
    assert!(selected_files(&plan).is_empty(), "{plan:?}");
    let mut warnings: Vec<_> = plan
        .warnings
        .iter()
        .filter(|w| w.r#type == "playwright-backend-unreachable" && w.line.is_some())
        .map(|w| (w.file.as_str(), w.line, w.message.as_str()))
        .collect();
    warnings.sort_unstable();
    let dynamic =
        "Cannot link this Playwright request to a backend route. Pass a static root-relative path.";
    assert_eq!(warnings, [
        ("broken/dynamic.spec.ts", Some(4), dynamic),
        ("broken/relative.spec.ts", Some(4), "Cannot read Playwright baseURL from playwright.broken.config.ts. Check the config and its projects."),
        ("readable/dynamic.spec.ts", Some(4), dynamic),
        ("readable/dynamic.spec.ts", Some(8), "Cannot resolve Playwright request. Check the static path and which project owns this file. The baseURL may be unreadable in playwright.broken.config.ts."),
    ]);
}

#[test]
fn playwright_unresolved_projects_can_override_root_scope() {
    let plan = run_fixture_plan("playwright-request-overrides", "src/routes/api/items.ts");
    assert_eq!(selected_files(&plan), ["sibling/items.spec.ts"]);
    assert_eq!(
        unreachable_warnings(&plan),
        [
            ("e2e/ignored.spec.ts", Some(4)),
            ("e2e/items.test.ts", Some(4)),
            ("other/items.spec.ts", Some(4)),
            ("sibling/items.spec.ts", Some(4)),
        ],
        "{:?}",
        plan.warnings
    );
    for warning in plan
        .warnings
        .iter()
        .filter(|w| w.r#type == "playwright-backend-unreachable")
    {
        assert!(warning.message.contains("playwright.broken.config.ts"));
        assert!(warning.message.contains("static path"));
        assert!(!warning.message.contains("playwright.config.ts"));
    }
}

#[test]
fn playwright_readable_projects_alone_do_not_warn_about_other_specs() {
    let root = fixture_root().with_file_name("playwright-request-overrides");
    let config = no_mistakes_core::config::resolve(&root, std::path::Path::new("readable.yml"));
    let mut args = vitest_setup_args(root, vec!["src/routes/api/items.ts".into()]);
    args.config = Some(config);
    args.framework = Some(TestFramework::Playwright);
    let plan = no_mistakes_test_plan::plan::detailed_plan(&args).unwrap();
    assert!(!plan.fallback_triggered, "{plan:?}");
    assert_eq!(selected_files(&plan), ["sibling/items.spec.ts"]);
    assert!(
        unreachable_warnings(&plan).is_empty(),
        "{:?}",
        plan.warnings
    );
}
