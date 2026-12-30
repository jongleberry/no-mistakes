#[test]
fn playwright_fetches_use_the_pages_own_tsconfig() {
    let source =
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/napi/playwright-app-alias");
    let fixture = no_mistakes::test_support::materialize_saved_fixture(&source);
    let root = fixture.path().canonicalize().unwrap();
    let options = || crate::options::test_json_arg(json!({ "root": root }).to_string());
    let edges: serde_json::Value =
        serde_json::from_str(&playwright_edges_json_impl(options()).unwrap()).unwrap();
    let tests: serde_json::Value =
        serde_json::from_str(&playwright_tests_json_impl(options()).unwrap()).unwrap();
    assert_eq!(tests["tests"][0]["fetchApis"], json!(["GET /api/items"]));
    assert!(edges["edges"]
        .as_array()
        .unwrap()
        .iter()
        .any(|edge| { edge["kind"] == "fetch" && edge["path"] == "/api/items" }));

    let request = json!({
        "root": root,
        "reports": [{ "type": "playwrightEdges" }, { "type": "playwrightTests" }]
    });
    let batch = super::analyze_project::analyze_project_json_impl(crate::options::test_json_arg(
        request.to_string(),
    ))
    .unwrap();
    let batch: serde_json::Value = serde_json::from_str(&batch).unwrap();
    assert_eq!(batch["reports"][0]["result"], edges);
    assert_eq!(batch["reports"][1]["result"], tests);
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
        let batch = super::analyze_project::analyze_project_json_impl(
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
