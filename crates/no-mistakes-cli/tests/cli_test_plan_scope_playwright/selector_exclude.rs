use super::*;

#[test]
fn fallback_route_dir_dot_frontend_boundaries_and_dot_slash_selector_exclude_match_graph() {
    let root = routes_fixture();
    let root_str = root.to_str().unwrap();

    // 1. Default fallback `app` directory still seeds route pages when no Next.js app is configured.
    let fallback_plan = run_plan(&[
        "tests",
        "plan", "playwright",
        "--full-suite-threshold=off",
        "--root",
        root_str,
        "--changed-file",
        "src/orders.ts",
        "--format",
        "json",
    ]);
    assert_eq!(
        fallback_plan["selected_tests"][0]["test_file"], "e2e/orders.spec.ts",
        "{fallback_plan:#}"
    );

    // 2. `frontendRoot: .` seeds route boundary files (`loading.tsx`) alongside `page.tsx`.
    let boundary_plan = run_plan(&[
        "tests",
        "plan", "playwright",
        "--full-suite-threshold=off",
        "--root",
        root_str,
        "--config",
        ".no-mistakes.dot-frontend.yml",
        "--changed-file",
        "src/spinner.ts",
        "--format",
        "json",
    ]);
    assert_eq!(
        boundary_plan["selected_tests"][0]["test_file"], "e2e/orders.spec.ts",
        "{boundary_plan:#}"
    );

    // 3. `selectorExclude: ["./components/**"]` excludes, as `components/**` does.
    let selector_plan = run_plan(&[
        "tests",
        "plan", "playwright",
        "--full-suite-threshold=off",
        "--root",
        root_str,
        "--config",
        ".no-mistakes.dot-slash-exclude.yml",
        "--changed-file",
        "src/badge.ts",
        "--format",
        "json",
    ]);
    assert_eq!(
        selector_plan["selected_tests"],
        serde_json::json!([]),
        "{selector_plan:#}"
    );
}
