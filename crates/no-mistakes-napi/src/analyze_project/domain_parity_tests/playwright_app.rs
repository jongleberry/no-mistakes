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
fn reassigned_playwright_setup_bindings_match_standalone_and_batch() {
    let root = repo_fixture(&["fixtures", "test-plan", "playwright-reassigned-setup"]);
    for (changed, expected) in [
        (
            json!(["harbor/stale-setup.ts", "harbor/stale-teardown.ts", "pier/stale-hook.ts"]),
            json!([]),
        ),
        (json!(["harbor/active-setup.ts"]), json!(["harbor/e2e/dock.spec.ts"])),
        (json!(["harbor/shadowed-setup.ts"]), json!(["harbor/e2e/dock.spec.ts"])),
    ] {
        let options = json!({ "root": root, "framework": "playwright", "changedFiles": changed });
        let standalone = parse_json(
            crate::tests_plan_json_impl(crate::options::test_json_arg(options.to_string()))
                .unwrap(),
        );
        let request = json!({
            "root": root,
            "reports": [{ "type": "testsPlan", "framework": "playwright", "changedFiles": changed }],
        });
        let output =
            analyze_project_json_impl(crate::options::test_json_arg(request.to_string())).unwrap();
        assert_eq!(report_results(&output), [standalone.clone()]);
        let selected: Vec<_> = standalone["selected_tests"]
            .as_array()
            .unwrap()
            .iter()
            .map(|item| item["test_file"].clone())
            .collect();
        assert_eq!(json!(selected), expected);
    }
}

#[test]
fn require_loaders_check_matches_standalone_and_batch() {
    let root = repo_fixture(&[
        "test-cases",
        "rules",
        "integration-test-no-mocks",
        "require-loaders",
    ]);
    let options = json!({ "root": root });
    let standalone = parse_json(
        crate::check_json_impl(crate::options::test_json_arg(options.to_string())).unwrap(),
    );
    let request = json!({
        "root": root,
        "reports": [{ "type": "check" }],
    });
    let output =
        analyze_project_json_impl(crate::options::test_json_arg(request.to_string())).unwrap();
    assert_eq!(report_results(&output), [standalone.clone()]);
    let pairs: Vec<_> = standalone["rules"]
        .as_array()
        .unwrap()
        .iter()
        .map(|f| (f["file"].as_str().unwrap(), f["line"].as_u64().unwrap()))
        .collect();
    assert_eq!(
        pairs,
        [
            ("integration-tests/imported-require.test.mts", 2),
            ("integration-tests/require-cases.test.mts", 17),
            ("integration-tests/require-cases.test.mts", 20),
            ("integration-tests/require-cases.test.mts", 24),
            ("integration-tests/require-cases.test.mts", 29),
            ("integration-tests/require-cases.test.mts", 32),
            ("integration-tests/require-cases.test.mts", 34),
        ]
    );
}

#[test]
fn intercept_clear_matches_standalone_and_batch() {
    let root = repo_fixture(&["test-cases", "playwright", "intercept-clear"]);
    for (config, expected_files) in [
        (
            ".no-mistakes.yml",
            json!(["app/feed/@modal/(..)note/[id]/page.tsx", "app/item/[id]/page.tsx"]),
        ),
        ("ignore-unanalyzable.yml", json!(["app/item/[id]/page.tsx"])),
        ("exclude-modal.yml", json!(["app/item/[id]/page.tsx"])),
    ] {
        let options = json!({ "root": root, "config": config });
        let standalone = parse_json(
            crate::check_json_impl(crate::options::test_json_arg(options.to_string())).unwrap(),
        );
        let request = json!({
            "root": root,
            "config": config,
            "reports": [{ "type": "check" }],
        });
        let output =
            analyze_project_json_impl(crate::options::test_json_arg(request.to_string())).unwrap();
        assert_eq!(report_results(&output), [standalone.clone()]);
        let files: Vec<_> = standalone["rules"]
            .as_array()
            .unwrap()
            .iter()
            .map(|r| r["file"].clone())
            .collect();
        assert_eq!(json!(files), expected_files, "{config}: {standalone:#?}");
    }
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
        (
            "nested-intercept-slot",
            "app/feed/@modal/inbox/@detail/(.)photo/[id]/page.tsx",
            json!(["specs/inbox.spec.ts"]),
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
