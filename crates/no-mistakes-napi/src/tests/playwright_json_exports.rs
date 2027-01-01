use super::*;

#[test]
fn playwright_json_exports_return_analyzer_reports() {
    let root = fixture("nextjs-coverage", "covered");
    let check = playwright_check_json_impl(crate::options::test_json_arg(
        json!({ "root": root }).to_string(),
    ))
    .unwrap();
    let check: serde_json::Value = serde_json::from_str(&check).unwrap();
    assert!(check["summary"]["totalRoutes"].as_u64().unwrap() > 0);

    let root = fixture("nextjs-coverage", "covered");
    let edges = playwright_edges_json_impl(crate::options::test_json_arg(
        json!({ "root": root }).to_string(),
    ))
    .unwrap();
    let edges: serde_json::Value = serde_json::from_str(&edges).unwrap();
    assert!(!edges["edges"].as_array().unwrap().is_empty());

    let root = fixture("nextjs-coverage", "covered");
    let related = playwright_related_json_impl(crate::options::test_json_arg(
        json!({
            "root": root,
            "files": ["web/app/settings/page.tsx"]
        })
        .to_string(),
    ))
    .unwrap();
    let related: serde_json::Value = serde_json::from_str(&related).unwrap();
    assert!(related["tests"]
        .as_array()
        .unwrap()
        .iter()
        .any(|test| test == "tests/e2e/settings.spec.ts"));

    let root = fixture("nextjs-coverage", "covered");
    let tests = playwright_tests_json_impl(crate::options::test_json_arg(
        json!({ "root": root }).to_string(),
    ))
    .unwrap();
    let tests: serde_json::Value = serde_json::from_str(&tests).unwrap();
    assert!(!tests["tests"].as_array().unwrap().is_empty());

    let root = fixture("nextjs-coverage", "covered");
    let error = playwright_related_json_impl(crate::options::test_json_arg(
        json!({ "root": root }).to_string(),
    ))
    .unwrap_err();
    assert!(error
        .reason
        .contains("files must contain at least one file"));
}

#[test]
fn tests_plan_json_ignores_deleted_changed_files() {
    let output = tests_plan_json_impl(crate::options::test_json_arg(
        json!({
            "framework": "vitest",
            "root": fixture_root("test-plan-config"),
            "changedFiles": ["web/app/deleted.tsx", "source.ts"],
            "limitFiles": 1
        })
        .to_string(),
    ))
    .unwrap();
    let plan: serde_json::Value = serde_json::from_str(&output).unwrap();

    assert_eq!(plan["fallback_triggered"], false);
    assert!(plan["fallback_reason"].is_null());
    // The direct test exhausts the budget. Only the remaining sample is capped.
    // Git has no record of the first path, so the plan also names it.
    let mut warnings: Vec<_> = plan["warnings"]
        .as_array()
        .unwrap()
        .iter()
        .map(|warning| {
            (
                warning["type"].as_str().unwrap(),
                warning["file"].as_str().unwrap(),
            )
        })
        .collect();
    warnings.sort_unstable();
    assert_eq!(
        warnings,
        [
            ("test-plan-group-truncated", "vitest.groups[2]"),
            ("unknown-changed-file", "web/app/deleted.tsx"),
        ],
        "{plan:#}"
    );
    let sample = &plan["groups"][2];
    assert_eq!(sample["type"], "sample");
    assert_eq!(sample["truncated"], true);
    assert_eq!(sample["selected_count"], 0);
    assert_eq!(sample["candidate_count"], 1);
    assert_eq!(plan["selected_tests"].as_array().unwrap().len(), 1);
    assert!(plan["selected_tests"]
        .as_array()
        .unwrap()
        .iter()
        .all(|test| test["reasons"]
            .as_array()
            .unwrap()
            .iter()
            .all(|reason| { reason["changed_file"] != "web/app/deleted.tsx" })));
}

#[test]
fn playwright_plan_json_reports_skipped_http_helpers() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/codebase-analysis/playwright-http-wrappers-skipped/fixture");
    let output = tests_plan_json_impl(crate::options::test_json_arg(json!({
        "fullSuiteThreshold": "off",
        "framework": "playwright",
        "root": root,
        "changedFiles": ["backend/users.ts"]
    })))
    .unwrap();
    let plan: serde_json::Value = serde_json::from_str(&output).unwrap();
    assert_eq!(
        plan["groups"][0]["selected"],
        json!(["e2e/dynamic.spec.ts", "e2e/static.spec.ts"])
    );
    assert!(plan["warnings"].as_array().unwrap().iter().any(|warning| {
        warning["type"] == "playwright-http-helper-skipped"
            && warning["file"] == "web/http/dynamic.ts"
            && warning["line"] == 5
    }));
}

#[test]
fn queues_json_returns_project_report() {
    let options = json!({ "root": fixture_root("queue-dashboard/good") }).to_string();
    let output = queues_json_impl(crate::options::test_json_arg(options)).unwrap();
    let value: serde_json::Value = serde_json::from_str(&output).unwrap();

    assert!(value["jobs"].as_array().unwrap().is_empty());
    assert!(value["diagnostics"].as_array().unwrap().is_empty());
}

#[test]
fn playwright_fetches_below_the_config_folder_match_in_mixed_batches() {
    let source =
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/napi/playwright-deep-alias");
    let fixture = no_mistakes::test_support::materialize_saved_fixture(&source);
    let root = fixture.path().canonicalize().unwrap();
    let options = || crate::options::test_json_arg(json!({ "root": root }).to_string());
    let page = || {
        crate::options::test_json_arg(
            json!({
                "root": root, "files": ["web/app/page.tsx"]
            })
            .to_string(),
        )
    };
    let direct = [
        playwright_check_json_impl(options()),
        playwright_edges_json_impl(options()),
        playwright_related_json_impl(page()),
        playwright_tests_json_impl(options()),
    ]
    .map(|result| serde_json::from_str::<serde_json::Value>(&result.unwrap()).unwrap());
    assert_eq!(direct[0]["summary"]["coveredFetchApis"], 1);
    assert!(direct[1]["edges"]
        .as_array()
        .unwrap()
        .iter()
        .any(|edge| { edge["kind"] == "fetch" && edge["path"] == "/api/items" }));
    assert_eq!(direct[2]["fetch_apis"], json!(["GET /api/items"]));
    assert_eq!(
        direct[3]["tests"][0]["fetchApis"],
        json!(["GET /api/items"])
    );

    let analyze = |reports: Vec<serde_json::Value>| {
        let request = json!({ "root": root, "reports": reports });
        let batch = crate::analyze_project::analyze_project_json_impl(
            crate::options::test_json_arg(request.to_string()),
        )
        .unwrap();
        serde_json::from_str::<serde_json::Value>(&batch).unwrap()
    };
    let symbols = json!({ "type": "symbols", "files": ["web/app/page.tsx"] });
    let isolated = analyze(vec![symbols.clone()]);
    let mut reports = vec![
        json!({ "type": "playwrightCheck" }),
        json!({ "type": "playwrightEdges" }),
        json!({ "type": "playwrightRelated", "files": ["web/app/page.tsx"] }),
        json!({ "type": "playwrightTests" }),
        symbols,
    ];
    for reuse_check in [false, true] {
        if reuse_check {
            reports.push(json!({ "type": "check" }));
        }
        no_mistakes::ast::begin_parse_count(&root);
        let batch = analyze(reports.clone());
        let counts = no_mistakes::ast::finish_parse_count(&root);
        for (index, expected) in direct.iter().enumerate() {
            assert_eq!(
                &batch["reports"][index]["result"], expected,
                "check={reuse_check}"
            );
        }
        assert_eq!(
            batch["reports"][4]["result"],
            isolated["reports"][0]["result"]
        );
        for path in [
            "web/app/page.tsx",
            "web/app/lib/load.ts",
            "web/tests/home.spec.ts",
        ] {
            assert_eq!(counts.get(&root.join(path)), Some(&1), "{counts:?}");
        }
    }
}

#[test]
fn graph_check_is_stable_with_a_playwright_report() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/napi/playwright-graph-alias")
        .canonicalize()
        .unwrap();
    let analyze = |reports: serde_json::Value| {
        let request = json!({"root":root,"reports":reports});
        let result = crate::analyze_project::analyze_project_json_impl(
            crate::options::test_json_arg(request.to_string()),
        )
        .unwrap();
        serde_json::from_str::<serde_json::Value>(&result).unwrap()["reports"][0]["result"].clone()
    };
    let alone = analyze(json!([{"type":"check"}]));
    let mixed = analyze(json!([{"type":"check"},{"type":"playwrightEdges"}]));
    assert_eq!(alone, mixed);
    assert_eq!(alone["rules"][0]["target"], "web/app/page.tsx");
}
