#[test]
fn playwright_check_napi_parses_each_source_file_once() {
    let source = no_mistakes::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/parser-count/playwright"),
    );
    let fixture = no_mistakes::test_support::materialize_saved_fixture(&source);
    let root = fixture.path().canonicalize().unwrap();

    no_mistakes::ast::begin_parse_count(&root);
    let output = playwright_check_json_impl(crate::options::test_json_arg(json!({ "root": root }).to_string())).unwrap();
    let counts = no_mistakes::ast::finish_parse_count(&root);
    let report: serde_json::Value = serde_json::from_str(&output).unwrap();
    let expected = [
        root.join("app/Widget.tsx"),
        root.join("app/page.tsx"),
        root.join("playwright.config.ts"),
        root.join("playwright.helper.ts"),
        root.join("tests/home.spec.ts"),
    ];

    assert_eq!(report["summary"]["totalRoutes"], 1);
    assert_eq!(counts.len(), expected.len(), "{counts:?}");
    assert!(counts.values().all(|count| *count == 1), "{counts:?}");
    for file in expected {
        assert_eq!(counts.get(&file), Some(&1), "{counts:?}");
    }
}

#[test]
fn playwright_wrapper_edges_have_cli_napi_and_analyze_project_parity() {
    let source = no_mistakes::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../fixtures/playwright/selector-wrappers"),
    );
    let fixture = no_mistakes::test_support::materialize_saved_fixture(&source);
    let root = fixture.path().canonicalize().unwrap();
    let check = playwright_check_json_impl(crate::options::test_json_arg(json!({ "root": root }).to_string())).unwrap();
    let check_value: serde_json::Value = serde_json::from_str(&check).unwrap();
    assert_eq!(check_value["summary"]["coveredSelectors"], 6);
    assert_eq!(check_value["summary"]["uncoveredSelectors"], 6);
    assert_eq!(
        check_value["selectors"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|selector| selector["covered"] == true)
            .count(),
        6
    );
    let mode = check_value["selectors"]
        .as_array()
        .unwrap()
        .iter()
        .find(|selector| selector["value"] == "mode")
        .unwrap();
    assert!(mode.get("helperReferences").is_none());

    let standalone = playwright_edges_json_impl(crate::options::test_json_arg(json!({ "root": root }).to_string())).unwrap();
    let standalone_value: serde_json::Value = serde_json::from_str(&standalone).unwrap();
    let selectors = standalone_value["edges"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|edge| edge["kind"] == "selector")
        .map(|edge| edge["selector"].as_str().unwrap())
        .collect::<Vec<_>>();

    for covered in [
        "aside-button",
        "default-button",
        "namespace-button",
        "namespace-native-name",
        "package-import-button",
        "workspace-export-button",
    ] {
        assert!(selectors.iter().any(|value| value.contains(covered)));
    }
    for uncovered in [
        "shadowed-button",
        "unconfigured-button",
        "ambiguous-button",
        "ambiguous-namespace-button",
        "recognized-missing-button",
    ] {
        assert!(!selectors.iter().any(|value| value.contains(uncovered)));
    }

    let request = json!({
            "root": root,
            "reports": [
                { "type": "playwrightCheck" },
                { "type": "playwrightEdges" }
            ]
        })
        .to_string();
    no_mistakes::ast::begin_parse_count(&root);
    let batched = super::analyze_project::analyze_project_json_impl(crate::options::test_json_arg(request)).unwrap();
    let counts = no_mistakes::ast::finish_parse_count(&root);
    let expected = [
        root.join("playwright.config.ts"),
        root.join("packages/locators/src/aside.ts"),
        root.join("tests/default-locator.ts"),
        root.join("tests/helpers.ts"),
        root.join("tests/namespace-locators.ts"),
        root.join("tests/page.spec.ts"),
        root.join("tests/unconfigured.ts"),
        root.join("web/page.tsx"),
    ];
    assert_eq!(counts.len(), expected.len(), "{counts:?}");
    assert!(counts.values().all(|count| *count == 1), "{counts:?}");
    for file in expected {
        assert_eq!(counts.get(&file), Some(&1), "{counts:?}");
    }
    let batched: serde_json::Value = serde_json::from_str(&batched).unwrap();
    assert_eq!(batched["reports"][0]["result"], check_value);
    assert_eq!(batched["reports"][1]["result"], standalone_value);
}

#[test]
fn playwright_wrapper_check_parses_each_requested_source_once() {
    let source = no_mistakes::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../fixtures/playwright/selector-wrappers"),
    );
    let fixture = no_mistakes::test_support::materialize_saved_fixture(&source);
    let root = fixture.path().canonicalize().unwrap();
    no_mistakes::ast::begin_parse_count(&root);
    playwright_check_json_impl(crate::options::test_json_arg(json!({ "root": root }).to_string())).unwrap();
    let counts = no_mistakes::ast::finish_parse_count(&root);

    assert_eq!(
        counts.get(&root.join("web/page.tsx")),
        Some(&1),
        "{counts:?}"
    );
    assert_eq!(
        counts.get(&root.join("tests/page.spec.ts")),
        Some(&1),
        "{counts:?}"
    );
    assert!(counts.values().all(|count| *count == 1), "{counts:?}");
}

#[test]
fn playwright_candidate_edges_do_not_confirm_node_coverage() {
    let source = no_mistakes::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-cases/codebase-analysis/playwright-root-opaque-pattern/fixture"),
    );
    let fixture = no_mistakes::test_support::materialize_saved_fixture(&source);
    let options = || crate::options::test_json_arg(json!({ "root": fixture.path() }).to_string());
    let check: serde_json::Value = serde_json::from_str(&playwright_check_json_impl(options()).unwrap()).unwrap();
    let edges: serde_json::Value = serde_json::from_str(&playwright_edges_json_impl(options()).unwrap()).unwrap();
    for key in ["routes", "selectors"] {
        let row = &check[key][0];
        assert_eq!(row["covered"], false, "{check}");
        assert_eq!(row["tests"], json!([]));
        assert_eq!(row["possibleTests"], json!(["desktop/orders.pw.ts"]));
    }
    assert_eq!(edges["edges"], json!([]));
    assert_eq!(edges["possibleEdges"].as_array().unwrap().len(), 2);
    let request = json!({
        "root": fixture.path(),
        "reports": [
            { "type": "playwrightRelated", "files": ["app/orders/page.tsx"] },
            { "type": "playwrightTests" }
        ]
    });
    let batch = super::analyze_project::analyze_project_json_impl(crate::options::test_json_arg(request.to_string())).unwrap();
    let batch: serde_json::Value = serde_json::from_str(&batch).unwrap();
    assert_eq!(batch["reports"][0]["result"]["tests"], json!(["desktop/orders.pw.ts"]));
    assert_eq!(batch["reports"][1]["result"]["tests"][0]["file"], "desktop/orders.pw.ts");
}

#[test]
fn playwright_fetches_use_the_pages_own_tsconfig() {
    let source = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/napi/playwright-app-alias");
    let fixture = no_mistakes::test_support::materialize_saved_fixture(&source);
    let root = fixture.path().canonicalize().unwrap();
    let options = || crate::options::test_json_arg(json!({ "root": root }).to_string());
    let edges: serde_json::Value =
        serde_json::from_str(&playwright_edges_json_impl(options()).unwrap()).unwrap();
    let tests: serde_json::Value =
        serde_json::from_str(&playwright_tests_json_impl(options()).unwrap()).unwrap();
    assert_eq!(tests["tests"][0]["fetchApis"], json!(["GET /api/items"]));
    assert!(edges["edges"].as_array().unwrap().iter().any(|edge| {
        edge["kind"] == "fetch" && edge["path"] == "/api/items"
    }));

    let request = json!({
        "root": root,
        "reports": [{ "type": "playwrightEdges" }, { "type": "playwrightTests" }]
    });
    let batch = super::analyze_project::analyze_project_json_impl(
        crate::options::test_json_arg(request.to_string()),
    ).unwrap();
    let batch: serde_json::Value = serde_json::from_str(&batch).unwrap();
    assert_eq!(batch["reports"][0]["result"], edges);
    assert_eq!(batch["reports"][1]["result"], tests);
}

#[test]
fn playwright_fetches_below_the_config_folder_match_in_mixed_batches() {
    let source = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/napi/playwright-deep-alias");
    let fixture = no_mistakes::test_support::materialize_saved_fixture(&source);
    let root = fixture.path().canonicalize().unwrap();
    let options = || crate::options::test_json_arg(json!({ "root": root }).to_string());
    let page = || crate::options::test_json_arg(json!({
        "root": root, "files": ["web/app/page.tsx"]
    }).to_string());
    let direct = [
        playwright_check_json_impl(options()),
        playwright_edges_json_impl(options()),
        playwright_related_json_impl(page()),
        playwright_tests_json_impl(options()),
    ].map(|result| serde_json::from_str::<serde_json::Value>(&result.unwrap()).unwrap());
    assert_eq!(direct[0]["summary"]["coveredFetchApis"], 1);
    assert!(direct[1]["edges"].as_array().unwrap().iter().any(|edge| {
        edge["kind"] == "fetch" && edge["path"] == "/api/items"
    }));
    assert_eq!(direct[2]["fetch_apis"], json!(["GET /api/items"]));
    assert_eq!(direct[3]["tests"][0]["fetchApis"], json!(["GET /api/items"]));

    let analyze = |reports: Vec<serde_json::Value>| {
        let request = json!({ "root": root, "reports": reports });
        let batch = super::analyze_project::analyze_project_json_impl(
            crate::options::test_json_arg(request.to_string()),
        ).unwrap();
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
            assert_eq!(&batch["reports"][index]["result"], expected, "check={reuse_check}");
        }
        assert_eq!(batch["reports"][4]["result"], isolated["reports"][0]["result"]);
        for path in ["web/app/page.tsx", "web/app/lib/load.ts", "web/tests/home.spec.ts"] {
            assert_eq!(counts.get(&root.join(path)), Some(&1), "{counts:?}");
        }
    }
}
