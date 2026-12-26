#[test]
fn prepared_react_usages_keep_unsupported_target_errors_local() {
    let root = category_fixture("react-traits-usages", "unsupported-target");
    let targets = ["src/Pebble.rs", "src/Pebble.tsx"];
    let reports = targets.map(|target| json!({ "type": "reactUsages", "target": target }));
    let request = json!({ "root": root, "reports": reports });
    let output =
        analyze_project_json_impl(crate::options::test_json_arg(request.to_string())).unwrap();
    let expected = targets.map(|target| {
        let options = json!({ "root": root, "target": target });
        parse_json(
            crate::react_usages_json_impl(crate::options::test_json_arg(options.to_string()))
                .unwrap(),
        )
    });
    assert_eq!(expected[0]["incompleteFiles"][0]["reason"], "parse-error");
    assert!(expected[1].get("incompleteFiles").is_none());
    assert_eq!(report_results(&output), expected);
}

#[test]
fn react_usages_rejects_a_missing_or_invalid_tsconfig() {
    let root = category_fixture("react-traits-usages", "imports");
    for tsconfig in ["no-such-tsconfig.json", "src/Button.tsx"] {
        let options = json!({
            "root": root,
            "target": "src/Button.tsx#Button",
            "tsconfig": tsconfig
        });
        let result =
            crate::react_usages_json_impl(crate::options::test_json_arg(options.to_string()));
        assert!(result.is_err(), "{tsconfig} must reject the call");
    }
}

#[test]
fn prepared_react_usages_resolve_imports_like_standalone() {
    for (fixture_name, target, tsconfig) in [
        ("imports", "src/Button.tsx#Button", None),
        ("imports", "src/Card.tsx#default", None),
        ("imports", "packages/ui/src/Badge.tsx#Badge", None),
        (
            "imports",
            "src/other/Button.tsx#Button",
            Some("tsconfig.other.json"),
        ),
        ("suffixes", "src/Button.client.tsx#Button", None),
    ] {
        let root = category_fixture("react-traits-usages", fixture_name);
        let mut options = json!({ "root": root, "target": target });
        let mut request = json!({
            "root": root,
            "reports": [{ "type": "reactUsages", "target": target }]
        });
        if let Some(tsconfig) = tsconfig {
            options["tsconfig"] = json!(tsconfig);
            request["tsconfig"] = json!(tsconfig);
        }
        let standalone = parse_json(
            crate::react_usages_json_impl(crate::options::test_json_arg(options.to_string()))
                .unwrap(),
        );
        let output =
            analyze_project_json_impl(crate::options::test_json_arg(request.to_string())).unwrap();

        assert!(!standalone["callsites"].as_array().unwrap().is_empty());
        // Only the forced tsconfig sends `@/Button` to `src/other`.
        if tsconfig.is_some() {
            let callsites = standalone["callsites"].as_array().unwrap();
            assert!(callsites.iter().any(|site| site["file"] == "src/Alias.tsx"));
        }
        assert_eq!(report_results(&output).remove(0), standalone, "{target}");
    }
}

#[test]
fn react_usages_names_the_files_it_cannot_parse_both_ways() {
    for (fixture_name, target, callsites, unread) in [
        ("broken-barrel", "src/Button.tsx#Button", vec![], "src/components/index.ts"),
        (
            "broken-scanned",
            "src/Button.tsx#Button",
            vec!["src/Page.tsx"],
            "src/Broken.tsx",
        ),
        (
            "js-jsx",
            "lib/Button.js#Button",
            vec![
                "src/BarrelPage.tsx",
                "src/JsPage.js",
                "src/ModulePage.mjs",
                "src/ReturnPage.js",
                "src/TsxPage.tsx",
            ],
            "src/BrokenPage.js",
        ),
    ] {
        let root = category_fixture("react-traits-usages", fixture_name);
        let options = json!({ "root": root, "target": target });
        let request = json!({
            "root": root,
            "reports": [{ "type": "reactUsages", "target": target }]
        });
        let standalone = parse_json(
            crate::react_usages_json_impl(crate::options::test_json_arg(options.to_string()))
                .unwrap(),
        );
        let output =
            analyze_project_json_impl(crate::options::test_json_arg(request.to_string())).unwrap();

        assert_eq!(report_results(&output).remove(0), standalone, "{fixture_name}");
        let files: Vec<_> = standalone["callsites"]
            .as_array()
            .unwrap()
            .iter()
            .map(|site| site["file"].as_str().unwrap())
            .collect();
        assert_eq!(files, callsites, "{fixture_name}");
        let incomplete = standalone["incompleteFiles"].as_array().unwrap();
        assert_eq!(incomplete.len(), 1, "{incomplete:#?}");
        assert_eq!(incomplete[0]["file"], unread);
        assert_eq!(incomplete[0]["reason"], "parse-error");
    }
}

/// The parser recovers from this error, so the declared types are known.
#[test]
fn a_target_with_a_recovered_error_keeps_its_prop_types_both_ways() {
    let root = category_fixture("react-traits-usages", "recovered-target");
    let target = "lib/Tag.tsx#Tag";
    for targets in [json!([]), json!(["src/Page.tsx"])] {
        let options = json!({ "root": root, "target": target, "targets": targets });
        let standalone = parse_json(
            crate::react_usages_json_impl(crate::options::test_json_arg(options.to_string()))
                .unwrap(),
        );
        assert_eq!(standalone["propTypes"], json!(["TagProps"]), "{targets}");
        assert_eq!(standalone["callsites"][0]["file"], "src/Page.tsx");

        let report = json!({ "type": "reactUsages", "target": target, "targets": targets });
        let request = json!({ "root": root, "reports": [report] });
        let output =
            analyze_project_json_impl(crate::options::test_json_arg(request.to_string())).unwrap();
        assert_eq!(report_results(&output), [standalone], "{targets}");
    }
}

#[test]
fn an_unread_target_is_named_both_ways() {
    let root = category_fixture("react-traits-usages", "unread-target");
    let target = "lib/Broken.tsx#Broken";
    let targets = ["src/UsesBroken.tsx"];
    let options = json!({ "root": root, "target": target, "targets": targets });
    let standalone = parse_json(
        crate::react_usages_json_impl(crate::options::test_json_arg(options.to_string())).unwrap(),
    );
    assert_eq!(standalone["callsites"][0]["file"], "src/UsesBroken.tsx");
    assert_eq!(standalone["incompleteFiles"][0]["file"], "lib/Broken.tsx");

    let report = json!({ "type": "reactUsages", "target": target, "targets": targets });
    let request = json!({ "root": root, "reports": [report] });
    let output =
        analyze_project_json_impl(crate::options::test_json_arg(request.to_string())).unwrap();
    assert_eq!(report_results(&output), [standalone]);
}

/// The shared pass, and once more for the names, however many reports ask.
#[test]
fn usage_reports_of_one_batch_share_the_parse_of_a_broken_target() {
    let saved = category_fixture("react-traits-usages", "recovered-target");
    let fixture = no_mistakes::test_support::materialize_saved_fixture(&saved);
    let root = fixture.path().canonicalize().unwrap();
    let tag = json!({ "type": "reactUsages", "target": "lib/Tag.tsx#Tag" });
    for reports in [json!([tag]), json!([tag, tag, tag])] {
        let request = json!({ "root": root, "reports": reports });
        no_mistakes::ast::begin_parse_count(&root);
        let output =
            analyze_project_json_impl(crate::options::test_json_arg(request.to_string())).unwrap();
        let parsed = no_mistakes::ast::finish_parse_count(&root);
        assert_eq!(parsed[&root.join("lib/Tag.tsx")], 2, "{reports}");
        for report in report_results(&output) {
            assert_eq!(report["propTypes"], json!(["TagProps"]));
        }
    }
}

#[test]
fn usage_reports_of_one_batch_parse_a_js_file_with_jsx_once() {
    let saved = category_fixture("react-traits-usages", "js-jsx");
    let fixture = no_mistakes::test_support::materialize_saved_fixture(&saved);
    let root = fixture.path().canonicalize().unwrap();
    let button = json!({ "type": "reactUsages", "target": "lib/Button.js#Button" });
    let icon = json!({ "type": "reactUsages", "target": "lib/Icon.js#Icon" });
    let batch = |reports: &[&serde_json::Value]| {
        let request = json!({ "root": root, "reports": reports });
        no_mistakes::ast::begin_parse_count(&root);
        let output =
            analyze_project_json_impl(crate::options::test_json_arg(request.to_string())).unwrap();
        let counts = no_mistakes::ast::finish_parse_count(&root);
        (report_results(&output), counts)
    };

    let (one, parsed_for_one) = batch(&[&button]);
    let (three, parsed_for_three) = batch(&[&button, &icon, &button]);
    assert_eq!(three[0], one[0]);
    assert_eq!(three[2], one[0]);
    assert_eq!(three[1]["callsites"][0]["file"], "src/TsxPage.tsx");
    assert_eq!(parsed_for_one[&root.join("src/JsPage.js")], 1);
    assert_eq!(parsed_for_three, parsed_for_one);
}

/// Flow is not supported, but the parser recovers and knows the declared types.
#[test]
fn a_js_component_with_flow_types_keeps_its_prop_types_both_ways() {
    let root = category_fixture("react-traits-usages", "recovered-target");
    let target = "lib/Card.js#Card";
    for targets in [json!([]), json!(["src/CardPage.tsx"])] {
        let options = json!({ "root": root, "target": target, "targets": targets });
        let standalone = parse_json(
            crate::react_usages_json_impl(crate::options::test_json_arg(options.to_string()))
                .unwrap(),
        );
        assert_eq!(standalone["propTypes"], json!(["CardProps"]), "{targets}");
        assert_eq!(standalone["callsites"][0]["file"], "src/CardPage.tsx");

        let report = json!({ "type": "reactUsages", "target": target, "targets": targets });
        let request = json!({ "root": root, "reports": [report] });
        let output =
            analyze_project_json_impl(crate::options::test_json_arg(request.to_string())).unwrap();
        assert_eq!(report_results(&output), [standalone], "{targets}");
    }
}
