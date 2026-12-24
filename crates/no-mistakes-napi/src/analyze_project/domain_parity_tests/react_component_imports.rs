#[test]
fn prepared_react_reports_resolve_imports_like_standalone() {
    let root = category_fixture("nextjs-fetches", "alias-imports");
    let targets = json!(["app/**/*.tsx"]);
    let options = json!({ "root": root, "targets": targets, "assertNoFetch": true });

    let analyze = parse_json(
        crate::react_analyze_json_impl(crate::options::test_json_arg(options.to_string())).unwrap(),
    );
    let check = parse_json(
        crate::react_check_json_impl(crate::options::test_json_arg(options.to_string())).unwrap(),
    );
    let fetches = parse_json(
        crate::fetches_json_impl(crate::options::test_json_arg(
            json!({ "root": root }).to_string(),
        ))
        .unwrap(),
    );
    let request = json!({
        "root": root,
        "reports": [
            { "type": "reactAnalyze", "targets": targets },
            { "type": "reactCheck", "targets": targets, "assertNoFetch": true }
        ]
    });
    let output =
        analyze_project_json_impl(crate::options::test_json_arg(request.to_string())).unwrap();

    let results = report_results(&output);
    assert_eq!(results, [analyze, check.clone()]);
    let aliased = |file: &str| file == "app/paths-alias/page.tsx";
    assert!(check
        .as_array()
        .unwrap()
        .iter()
        .any(|violation| violation["file"].as_str().is_some_and(aliased)));
    assert!(fetches["routes"].as_array().unwrap().iter().any(|route| {
        route["file"].as_str().is_some_and(aliased)
            && route["apiCalls"][0]["path"] == "/api/loader"
    }));
}

#[test]
fn a_parse_error_two_components_below_the_target_is_reported() {
    let root = category_fixture("nextjs-fetches", "broken-grandchild");
    let targets = json!(["app/page.tsx"]);
    for report in ["reactAnalyze", "reactCheck"] {
        let request = json!({
            "root": root,
            "reports": [{ "type": report, "targets": targets, "assertNoFetch": true }]
        });
        let error =
            analyze_project_json_impl(crate::options::test_json_arg(request.to_string()))
                .expect_err(report);
        assert!(error.to_string().contains("Broken.tsx"), "{report}: {error}");
    }
}
