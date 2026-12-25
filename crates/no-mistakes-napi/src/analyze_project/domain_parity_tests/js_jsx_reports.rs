// `.js` files with JSX, and files that do not parse, in every report that
// reaches them: the separate call and the batch give the same answer.

type Call = fn(serde_json::Value) -> napi::Result<String>;

fn separate(call: Call, root: &Path, options: &serde_json::Value) -> napi::Result<String> {
    let mut options = options.clone();
    options["root"] = json!(root);
    call(crate::options::test_json_arg(options.to_string()))
}

fn batched(
    root: &Path,
    report: &str,
    options: &serde_json::Value,
) -> napi::Result<Vec<serde_json::Value>> {
    let mut report = json!({ "type": report });
    for (name, value) in options.as_object().unwrap() {
        report[name] = value.clone();
    }
    let request = json!({ "root": root, "reports": [report] });
    analyze_project_json_impl(crate::options::test_json_arg(request.to_string()))
        .map(|output| report_results(&output))
}

#[track_caller]
fn same_both_ways(
    fixture: &str,
    report: &str,
    call: Call,
    options: serde_json::Value,
) -> serde_json::Value {
    let root = category_fixture("nextjs-fetches", fixture);
    let separate = parse_json(separate(call, &root, &options).unwrap());
    let batch = batched(&root, report, &options).unwrap();
    assert_eq!(batch, std::slice::from_ref(&separate), "{report}");
    separate
}

fn unread(report: &serde_json::Value) -> Vec<&str> {
    let files = report["incompleteFiles"].as_array().unwrap();
    files.iter().map(|file| file["file"].as_str().unwrap()).collect()
}

#[test]
fn fetch_and_playwright_reports_name_the_unread_file_both_ways() {
    for (report, call, options) in [
        ("fetches", crate::fetches_json_impl as Call, json!({})),
        ("playwrightCheck", crate::playwright_check_json_impl, json!({})),
        ("playwrightEdges", crate::playwright_edges_json_impl, json!({})),
        ("playwrightTests", crate::playwright_tests_json_impl, json!({})),
        (
            "playwrightRelated",
            crate::playwright_related_json_impl,
            json!({ "files": ["app/menu/page.tsx"] }),
        ),
    ] {
        let value = same_both_ways("js-jsx", report, call, options);
        assert_eq!(unread(&value), ["ui/Broken.js"], "{report}");
        assert_eq!(value["incompleteFiles"][0]["reason"], "parse-error");
    }
}

#[test]
fn react_reports_keep_their_arrays_and_name_the_unread_file_on_request() {
    let targets = json!(["app/**/page.tsx"]);
    for (report, call, items) in [
        ("reactAnalyze", crate::react_analyze_json_impl as Call, "components"),
        ("reactCheck", crate::react_check_json_impl, "findings"),
    ] {
        let mut options = json!({ "targets": targets });
        if report == "reactCheck" {
            options["assertNoFetch"] = json!(true);
        }
        let array = same_both_ways("js-jsx", report, call, options.clone());
        let mut options = options;
        options["includeDiagnostics"] = json!(true);
        let object = same_both_ways("js-jsx", report, call, options);
        assert_eq!(object[items], array, "{report}");
        assert_eq!(unread(&object), ["ui/Broken.js"], "{report}");
        let named = |row: &serde_json::Value| row["file"] == "app/menu/page.tsx";
        assert!(array.as_array().unwrap().iter().any(named), "{report}");
    }
}

#[test]
fn react_check_rejects_an_unread_target_unless_the_result_can_name_it() {
    let root = category_fixture("nextjs-fetches", "js-jsx");
    let mut options = json!({ "targets": ["ui/*.js"], "assertNoFetch": true });
    let alone = separate(crate::react_check_json_impl, &root, &options).unwrap_err().reason.clone();
    assert!(alone.contains("ui/Broken.js") && alone.contains("includeDiagnostics"), "{alone}");
    assert!(!alone.contains("ui/Menu.js"), "{alone}");
    let batch = batched(&root, "reactCheck", &options).unwrap_err().reason.clone();
    assert_eq!(batch, alone);

    options["includeDiagnostics"] = json!(true);
    let report = same_both_ways("js-jsx", "reactCheck", crate::react_check_json_impl, options);
    assert_eq!(unread(&report), ["ui/Broken.js"]);
    assert_eq!(report["findings"][0]["file"], "ui/Menu.js");
    assert_eq!(report["findings"].as_array().unwrap().len(), 1);
}

#[test]
fn files_that_are_not_js_are_named_both_ways() {
    let targets = json!(["app/**/*.tsx"]);
    for (fixture, broken) in [
        ("broken-grandchild", "Broken.tsx"),
        ("layout-analysis-parse-error", "layout.tsx"),
        ("layout-target-matcher-parse-error", "layout.tsx"),
        ("route-analysis-parse-error", "page.tsx"),
        ("route-target-matcher-parse-error", "page.tsx"),
    ] {
        for (report, call) in [
            ("reactAnalyze", crate::react_analyze_json_impl as Call),
            ("reactCheck", crate::react_check_json_impl),
        ] {
            let mut options = json!({ "targets": targets, "includeDiagnostics": true });
            if report == "reactCheck" {
                options["assertNoFetch"] = json!(true);
            }
            let value = same_both_ways(fixture, report, call, options);
            assert!(unread(&value).iter().any(|file| file.ends_with(broken)), "{fixture}");
        }
    }
}

#[test]
fn react_and_playwright_reports_of_a_batch_agree_on_one_file() {
    let root = category_fixture("nextjs-fetches", "js-jsx");
    let request = json!({
        "root": root,
        "reports": [
            { "type": "reactUsages", "target": "ui/Menu.js#Menu" },
            { "type": "reactAnalyze", "targets": ["ui/Menu.js"] },
            { "type": "playwrightEdges" }
        ]
    });
    let output =
        analyze_project_json_impl(crate::options::test_json_arg(request.to_string())).unwrap();
    let results = report_results(&output);
    assert_eq!(results[0]["callsites"][0]["file"], "app/menu/page.tsx");
    assert_eq!(results[1][0]["name"], "Menu");
    let edges = results[2]["edges"].as_array().unwrap();
    assert!(edges.iter().any(|edge| edge["path"] == "/api/menu"));
}
