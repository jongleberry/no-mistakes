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
        assert_eq!(report_results(&output), std::slice::from_ref(&standalone));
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
