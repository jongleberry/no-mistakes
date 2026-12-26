#[test]
fn a_playwright_check_of_one_app_warns_like_the_standalone_call() {
    let root = category_fixture("codebase-analysis", "playwright-unread-two-apps");
    let warnings = |config: &str, selection: Value| {
        let mut options = json!({ "root": root, "config": config });
        let fields = options.as_object_mut().unwrap();
        fields.extend(selection.as_object().unwrap().clone());
        let standalone = crate::playwright_check_json_impl(crate::options::test_json_arg(
            options.to_string(),
        ));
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
