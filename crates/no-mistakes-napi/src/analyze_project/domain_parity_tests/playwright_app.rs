#[test]
fn a_playwright_check_of_one_app_warns_like_the_standalone_call() {
    let root = category_fixture("codebase-analysis", "playwright-unread-two-apps");
    let warnings = |config: &str, selection: Value| {
        let mut options = json!({ "root": root, "config": config });
        let fields = options.as_object_mut().unwrap();
        fields.extend(selection.as_object().unwrap().clone());
        let standalone =
            crate::playwright_check_json_impl(crate::options::test_json_arg(options.to_string()));
        let standalone = parse_json(standalone.unwrap());

        let mut report = selection;
        report["type"] = json!("playwrightCheck");
        let request = json!({ "root": root, "config": config, "reports": [report] });
        let output = analyze_project_json_impl(crate::options::test_json_arg(request.to_string()));
        let analyzed = report_results(&output.unwrap()).pop().unwrap();
        assert_eq!(analyzed, standalone);
        standalone.get("browserSettingWarnings").cloned()
    };

    // The specs of the shop app match no selector of the admin app.
    for config in ["unbound.no-mistakes.yml", "lost.no-mistakes.yml"] {
        assert_eq!(warnings(config, json!({ "app": "admin" })), None);
    }
    // Without `app`, a call that no app answers is still named.
    let lost = warnings("lost.no-mistakes.yml", json!({ "project": "shop" })).unwrap();
    assert!(lost[0].as_str().unwrap().contains("getByTestId(receipt)"));
}

#[test]
fn prepared_dependents_keep_integration_route_coverage_without_playwright_reports() {
    let root = repo_fixture(&["fixtures", "playwright", "integration-route-coverage"]);
    let page = "web/app/healthz/page.tsx";
    let standalone = parse_json(
        crate::codebase::dependents_json_impl(json!({"root": root, "files": [page]})).unwrap(),
    );
    assert_eq!(
        standalone["files"],
        json!([{"path": "integration/web.test.ts", "depth": 1, "via": ["route-test"]}])
    );
    let options = json!({
        "root": root,
        "reports": [
            {"type": "dependents", "files": [page]},
            {"type": "dependents", "files": [page], "relationships": ["import"]}
        ]
    });
    let output = analyze_project_json_impl(crate::options::test_json_arg(options)).unwrap();
    let reports = report_results(&output);
    assert_eq!(reports[0], standalone);
    assert_eq!(reports[1]["files"], json!([]));
}

#[test]
fn intercepted_routes_match_between_standalone_and_analyze_project_apis() {
    let root = repo_fixture(&["test-cases", "playwright", "intercepted-routes"]);
    let standalone_check = parse_json(
        crate::playwright_check_json_impl(crate::options::test_json_arg(
            json!({ "root": root }).to_string(),
        ))
        .unwrap(),
    );
    let batched_check = analyze_project_json_impl(crate::options::test_json_arg(
        json!({ "root": root, "reports": [{ "type": "playwrightCheck" }] }).to_string(),
    ))
    .unwrap();
    assert_eq!(report_results(&batched_check)[0], standalone_check);
    assert_eq!(standalone_check["warnings"].as_array().unwrap().len(), 6);

    for (fixture_name, changed, expected) in [
        (
            "intercept-depth",
            "app/feed/@modal/(..)photo/[id]/page.tsx",
            json!(["specs/navigation.spec.ts"]),
        ),
        (
            "intercepted-routes",
            "app/feed/@modal/(..)photo/[id]/page.tsx",
            json!([
                "specs/feed-archive.spec.ts",
                "specs/feed.spec.ts",
                "specs/item-direct.spec.ts"
            ]),
        ),
        (
            "intercepted-routes",
            "app/(shop)/gallery/grid/@drawer/(..)(..)photo/[id]/page.tsx",
            json!(["specs/gallery-grid.spec.ts"]),
        ),
    ] {
        let root = repo_fixture(&["test-cases", "playwright", fixture_name]);
        let options = json!({
            "root": root,
            "framework": "playwright",
            "changedFiles": [changed],
        });
        let standalone_plan = parse_json(
            crate::tests_plan_json_impl(crate::options::test_json_arg(options.to_string()))
                .unwrap(),
        );
        let mut report = options.clone();
        report["type"] = json!("testsPlan");
        let batched_plan = analyze_project_json_impl(crate::options::test_json_arg(
            json!({ "root": root, "reports": [report] }).to_string(),
        ))
        .unwrap();
        assert_eq!(report_results(&batched_plan)[0], standalone_plan);
        let files: Vec<&str> = standalone_plan["selected_tests"]
            .as_array()
            .unwrap()
            .iter()
            .map(|entry| entry["test_file"].as_str().unwrap())
            .collect();
        let mut files = files;
        files.sort_unstable();
        assert_eq!(
            json!(files),
            expected,
            "{fixture_name} {changed}: {standalone_plan}"
        );
    }
}
