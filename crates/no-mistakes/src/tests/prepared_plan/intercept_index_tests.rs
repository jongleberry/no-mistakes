// no-mistakes-disable-file test-correspondence: this plan exercises the Playwright route graph through src/tests/prepared_plan/
use super::*;

#[test]
fn playwright_builds_one_intercepted_page_index_per_frontend() {
    let source = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/test-plan/playwright-intercept-index");
    let fixture = crate::test_support::materialize_saved_fixture(&source);
    let root = fixture.path().canonicalize().unwrap();
    let mut args = framework_args(&root, TestFramework::Playwright);
    args.changed_file = vec![root.join("app/feed/today/recent/page.tsx")];

    let observer = crate::diagnostics::InvocationObserver::new(true);
    let plan = crate::diagnostics::with_observer(Some(Arc::clone(&observer)), || {
        crate::tests::plan::generate_plan(&args).unwrap()
    });

    assert_eq!(plan.selected_tests.len(), 1);
    assert_eq!(plan.selected_tests[0].test_file, "specs/confirmed.spec.ts");
    let partial_lines: Vec<_> = plan
        .warnings
        .iter()
        .filter(|w| {
            w.r#type == "playwright-navigation-unresolved" && w.file == "specs/partial.spec.ts"
        })
        .filter_map(|w| w.line)
        .collect();
    assert_eq!(partial_lines, [4, 5, 6]);
    assert_eq!(
        observer.snapshot().work["playwright.intercept_index_builds"],
        1
    );
}
