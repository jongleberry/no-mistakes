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
    for (fixture, report, call, items, target, file) in [
        (
            "js-jsx",
            "reactAnalyze",
            crate::react_analyze_json_impl as Call,
            "components",
            "app/**/page.tsx",
            "ui/Broken.js",
        ),
        (
            "react-unread-child",
            "reactCheck",
            crate::react_check_json_impl,
            "findings",
            "app/own/page.tsx",
            "ui/Broken.tsx",
        ),
    ] {
        let mut options = json!({ "targets": [target] });
        if report == "reactCheck" {
            options["assertNoFetch"] = json!(true);
        }
        let array = same_both_ways(fixture, report, call, options.clone());
        options["includeDiagnostics"] = json!(true);
        let object = same_both_ways(fixture, report, call, options);
        assert_eq!(object[items], array, "{report}");
        assert_eq!(unread(&object), [file], "{report}");
        assert!(!array.as_array().unwrap().is_empty(), "{report}");
    }
}

#[test]
fn react_check_validates_literals_but_only_analyzes_globs_when_enabled() {
    let root = category_fixture("nextjs-fetches", "disabled-react-check");
    let call = crate::react_check_json_impl;
    for enabled in [false, true] {
        let literal = json!({ "targets": ["MissingBloom.tsx"], "assertNoFetch": enabled });
        let error = separate(call, &root, &literal).unwrap_err().reason.clone();
        assert!(error.contains("not a file: MissingBloom.tsx"), "{error}");
        assert_eq!(batched(&root, "reactCheck", &literal).unwrap_err().reason, error);
    }
    let mut options = json!({ "targets": ["Missing*.tsx"] });
    let standalone = parse_json(separate(call, &root, &options).unwrap());
    assert_eq!(standalone, json!([]));
    assert_eq!(batched(&root, "reactCheck", &options).unwrap(), [standalone]);

    options["assertNoFetch"] = json!(true);
    let error = separate(call, &root, &options).unwrap_err().reason.clone();
    assert!(error.contains("frontend root not found"), "{error}");
    let batch = batched(&root, "reactCheck", &options).unwrap_err().reason.clone();
    assert_eq!(batch, error);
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
fn react_check_rejects_an_unread_child_unless_the_target_already_fails() {
    let root = category_fixture("nextjs-fetches", "react-unread-child");
    let call = crate::react_check_json_impl as Call;
    for targets in [
        json!(["app/child/page.tsx"]),
        json!(["app/grandchild/page.tsx"]),
        json!(["app/own/page.tsx", "app/child/page.tsx"]),
    ] {
        let mut options = json!({ "targets": targets, "assertNoFetch": true });
        let alone = separate(call, &root, &options).unwrap_err().reason.clone();
        assert!(alone.contains("ui/Broken.tsx"), "{alone}");
        assert!(alone.contains("includeDiagnostics"), "{alone}");
        let batch = batched(&root, "reactCheck", &options).unwrap_err().reason.clone();
        assert_eq!(batch, alone);

        options["includeDiagnostics"] = json!(true);
        let report = same_both_ways("react-unread-child", "reactCheck", call, options);
        assert_eq!(unread(&report), ["ui/Broken.tsx"], "{targets}");
    }
    let plain = json!({ "targets": ["app/plain/page.tsx"], "assertNoFetch": true });
    assert_eq!(same_both_ways("react-unread-child", "reactCheck", call, plain), json!([]));
    let off = json!({ "targets": ["app/child/page.tsx"] });
    assert_eq!(same_both_ways("react-unread-child", "reactCheck", call, off), json!([]));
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

#[test]
fn react_route_targets_distinguish_literal_paths_from_classes() {
    let root = category_fixture("react-traits-usages", "route-targets");
    for (report, call, mut options) in [
        ("reactAnalyze", crate::react_analyze_json_impl as Call, json!({})),
        ("reactCheck", crate::react_check_json_impl, json!({"assertNoFetch": true})),
        ("reactUsages", crate::react_usages_json_impl, json!({"target": "app/Widget.tsx#Widget"})),
    ] {
        for (target, expected) in [
            ("app/[slug]", Some("app/[slug]/page.tsx")),
            ("app/[slug]/page.tsx", Some("app/[slug]/page.tsx")),
            ("[slug]/page.tsx", Some("app/[slug]/page.tsx")),
            ("app/[ab]/page.tsx", Some("app/a/page.tsx")),
            ("app/[xy]/page.tsx", None),
        ] {
            options["targets"] = json!([target]);
            let direct = parse_json(separate(call, &root, &options).unwrap());
            assert_eq!(batched(&root, report, &options).unwrap(), std::slice::from_ref(&direct));
            let rows = direct.get("callsites").unwrap_or(&direct).as_array().unwrap();
            let files: Vec<_> = rows.iter().map(|row| row["file"].as_str().unwrap()).collect();
            assert_eq!(files, expected.into_iter().collect::<Vec<_>>(), "{report} {target}");
        }
        options["targets"] = json!(["app/**/*.tsx", "app/[slug]/typo.tsx"]);
        for error in [
            separate(call, &root, &options).unwrap_err(),
            batched(&root, report, &options).unwrap_err(),
        ] {
            assert!(error.reason.contains("not a file: app/[slug]/typo.tsx"), "{error}");
        }
    }
}

#[test]
fn frontend_literals_do_not_mask_frontend_globs() {
    let root = category_fixture("react-traits-usages", "route-targets");
    let options = json!({"targets": ["Widget.tsx", "a/*.tsx"]});
    let direct = parse_json(separate(crate::react_analyze_json_impl, &root, &options).unwrap());
    assert_eq!(batched(&root, "reactAnalyze", &options).unwrap(), std::slice::from_ref(&direct));
    let files: Vec<_> = direct.as_array().unwrap().iter().map(|row| row["file"].as_str().unwrap()).collect();
    assert_eq!(files, ["app/Widget.tsx", "app/a/page.tsx"]);
}

#[test]
fn root_literal_survives_an_unmatched_pattern_without_a_frontend() {
    let root = category_fixture("nextjs-fetches", "disabled-react-check");
    let options = json!({"targets": ["seedling.ts", "absent*.tsx"]});
    let direct = parse_json(separate(crate::react_analyze_json_impl, &root, &options).unwrap());
    assert_eq!(batched(&root, "reactAnalyze", &options).unwrap(), [direct]);
}
