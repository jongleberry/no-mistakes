#[test]
fn prepared_react_reports_resolve_imports_like_standalone() {
    let root = category_fixture("nextjs-fetches", "alias-imports");
    let targets = json!(["app/**/*.tsx"]);
    let options = json!({ "root": root, "targets": targets });
    let check_options = json!({ "root": root, "targets": targets, "assertNoFetch": true });

    let analyze = parse_json(
        crate::react_analyze_json_impl(crate::options::test_json_arg(options.to_string())).unwrap(),
    );
    let check = parse_json(
        crate::react_check_json_impl(crate::options::test_json_arg(check_options.to_string()))
            .unwrap(),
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
fn parse_errors_are_reported_the_same_standalone_and_prepared() {
    for (fixture_name, target, broken) in [
        ("broken-grandchild", "app/page.tsx", "Broken.tsx"),
        ("layout-analysis-parse-error", "app/**/*.tsx", "layout.tsx"),
        ("layout-target-matcher-parse-error", "app/**/*.tsx", "layout.tsx"),
        ("route-analysis-parse-error", "app/**/*.tsx", "page.tsx"),
        ("route-target-matcher-parse-error", "app/**/*.tsx", "page.tsx"),
    ] {
        let root = category_fixture("nextjs-fetches", fixture_name);
        for (report, call) in [
            (
                "reactAnalyze",
                crate::react_analyze_json_impl as fn(_) -> napi::Result<String>,
            ),
            ("reactCheck", crate::react_check_json_impl),
        ] {
            let mut options = json!({ "root": root, "targets": [target] });
            let mut request = json!({
                "root": root,
                "reports": [{ "type": report, "targets": [target] }]
            });
            // `reactAnalyze` rejects an option that it does not read.
            if report == "reactCheck" {
                options["assertNoFetch"] = json!(true);
                request["reports"][0]["assertNoFetch"] = json!(true);
            }
            let standalone = call(crate::options::test_json_arg(options.to_string()))
                .expect_err(report)
                .reason
                .clone();
            let prepared =
                analyze_project_json_impl(crate::options::test_json_arg(request.to_string()))
                    .expect_err(report)
                    .reason
                    .clone();
            assert!(standalone.contains(broken), "{fixture_name}: {standalone}");
            // The prepared message names the file a second time, as `parsing <path>:`.
            let path = standalone
                .strip_prefix("failed to parse ")
                .and_then(|rest| rest.split_once(": "))
                .map(|(path, _)| path)
                .unwrap();
            let prepared = prepared.replace(&format!("parsing {path}: "), "");
            assert_eq!(prepared, standalone, "{fixture_name} {report}");
        }
    }
}

#[test]
fn react_reports_resolve_with_a_forced_tsconfig_like_prepared() {
    let root = category_fixture("nextjs-fetches", "forced-tsconfig");
    let targets = json!(["app/**/*.tsx"]);
    let options = json!({
        "root": root,
        "targets": targets,
        "tsconfig": "tsconfig.app.json"
    });
    let mut check_options = options.clone();
    check_options["assertNoFetch"] = json!(true);
    let request = json!({
        "root": root,
        "tsconfig": "tsconfig.app.json",
        "reports": [
            { "type": "reactAnalyze", "targets": targets },
            { "type": "reactCheck", "targets": targets, "assertNoFetch": true }
        ]
    });

    let analyze = parse_json(
        crate::react_analyze_json_impl(crate::options::test_json_arg(options.to_string())).unwrap(),
    );
    let check = parse_json(
        crate::react_check_json_impl(crate::options::test_json_arg(check_options.to_string()))
            .unwrap(),
    );
    let output =
        analyze_project_json_impl(crate::options::test_json_arg(request.to_string())).unwrap();

    // Only `tsconfig.app.json` sends `@/Loader` to `src`.
    assert!(check
        .as_array()
        .unwrap()
        .iter()
        .any(|violation| violation["file"] == "app/page.tsx"));
    assert_eq!(report_results(&output), [analyze, check]);
}

#[test]
fn react_reports_reject_a_missing_tsconfig() {
    let root = category_fixture("nextjs-fetches", "forced-tsconfig");
    let options = json!({ "root": root, "tsconfig": "no-such-tsconfig.json" });
    for call in [
        crate::react_analyze_json_impl as fn(_) -> napi::Result<String>,
        crate::react_check_json_impl,
    ] {
        assert!(call(crate::options::test_json_arg(options.to_string())).is_err());
    }
}
