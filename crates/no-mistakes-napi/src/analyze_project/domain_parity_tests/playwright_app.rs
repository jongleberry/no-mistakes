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
    for stale in [
        "harbor/stale-setup.ts",
        "harbor/stale-teardown.ts",
        "pier/stale-hook.ts",
        "dock/stale-spread.ts",
        "shared/ext-setup.ts",
        "shared/ext-setup-ci.ts",
        "shared/ext-alias.ts",
        "shared/ext-helper.ts",
        "shared/ext-spread-base.ts",
        "shared/ext-spread-ci.ts",
    ] {
        let deps = parse_json(
            crate::codebase::dependents_json_impl(json!({ "root": root, "files": [stale] }))
                .unwrap(),
        );
        let deps_req = json!({ "root": root, "reports": [{ "type": "dependents", "files": [stale] }] });
        let deps_batch =
            analyze_project_json_impl(crate::options::test_json_arg(deps_req)).unwrap();
        assert_eq!(report_results(&deps_batch), std::slice::from_ref(&deps));
        let expected_deps = if stale == "shared/ext-helper.ts" {
            json!([{ "path": "shared/ext-setup.ts", "depth": 1, "via": ["import"], "roles": ["compiler", "runtime"] }])
        } else {
            json!([])
        };
        assert_eq!(deps["files"], expected_deps, "{stale}: {deps}");
    }
    for (changed, expected, config_prefix, expect_warning) in [
        (json!(["harbor/stale-setup.ts"]), json!(["harbor/e2e/dock.spec.ts"]), "harbor/", true),
        (json!(["pier/stale-hook.ts"]), json!(["pier/e2e/ferry.spec.ts"]), "pier/", true),
        (json!(["dock/stale-spread.ts"]), json!(["dock/e2e/berth.spec.ts"]), "dock/", true),
        (json!(["shared/ext-setup.ts"]), json!(["nest/e2e/owl.spec.ts"]), "nest/", true),
        (json!(["shared/ext-setup-ci.ts"]), json!(["nest/e2e/owl.spec.ts"]), "nest/", true),
        (json!(["shared/ext-alias.ts"]), json!(["nest/e2e/owl.spec.ts"]), "nest/", true),
        (json!(["shared/ext-helper.ts"]), json!(["nest/e2e/owl.spec.ts"]), "nest/", true),
        (
            json!(["shared/ext-spread-base.ts"]),
            json!(["spread-nest/e2e/heron.spec.ts"]),
            "spread-nest/",
            true,
        ),
        (
            json!(["shared/ext-spread-ci.ts"]),
            json!(["spread-nest/e2e/heron.spec.ts"]),
            "spread-nest/",
            true,
        ),
        (json!(["cove/active-setup.ts"]), json!(["cove/e2e/bay.spec.ts"]), "cove/", false),
        (json!(["cove/shadowed-setup.ts"]), json!(["cove/e2e/bay.spec.ts"]), "cove/", false),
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
        assert_eq!(report_results(&output), std::slice::from_ref(&standalone));
        let selected: Vec<_> = standalone["selected_tests"]
            .as_array()
            .unwrap()
            .iter()
            .map(|item| item["test_file"].clone())
            .collect();
        assert_eq!(json!(selected), expected, "{changed}: {standalone}");
        let has_warn = standalone["warnings"]
            .as_array()
            .is_some_and(|w| w.iter().any(|item| {
                item["file"].as_str().is_some_and(|f| f.starts_with(config_prefix))
                    && item["message"].as_str().is_some_and(|m| m.contains("could not be resolved statically"))
            }));
        assert_eq!(has_warn, expect_warning, "{changed}: {standalone}");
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
    for (config, expected) in [
        (
            ".no-mistakes.yml",
            vec![
                ("integration-tests/dynamic-require.test.mts", 5),
                ("integration-tests/dynamic-require.test.mts", 6),
                ("integration-tests/dynamic-require.test.mts", 7),
                ("integration-tests/dynamic-require.test.mts", 8),
                ("integration-tests/imported-require.test.mts", 2),
                ("integration-tests/require-cases.test.mts", 4),
                ("integration-tests/require-cases.test.mts", 17),
                ("integration-tests/require-cases.test.mts", 20),
                ("integration-tests/require-cases.test.mts", 24),
                ("integration-tests/require-cases.test.mts", 29),
                ("integration-tests/require-cases.test.mts", 32),
                ("integration-tests/require-cases.test.mts", 34),
                ("integration-tests/require-cases.test.mts", 44),
                ("integration-tests/unknown-member.test.mts", 2),
            ],
        ),
        (
            "ignore-unanalyzable.yml",
            vec![
                ("integration-tests/require-cases.test.mts", 17),
                ("integration-tests/require-cases.test.mts", 20),
                ("integration-tests/require-cases.test.mts", 24),
                ("integration-tests/require-cases.test.mts", 29),
                ("integration-tests/require-cases.test.mts", 32),
                ("integration-tests/require-cases.test.mts", 34),
            ],
        ),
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
        let pairs: Vec<_> = standalone["rules"]
            .as_array()
            .unwrap()
            .iter()
            .map(|f| (f["file"].as_str().unwrap(), f["line"].as_u64().unwrap()))
            .collect();
        assert_eq!(pairs, expected, "{config}: {standalone:#?}");
    }
}
