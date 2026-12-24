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
fn react_usages_fails_on_a_barrel_or_scanned_file_that_does_not_parse() {
    for (fixture_name, broken) in [
        ("broken-barrel", "index.ts"),
        ("broken-scanned", "Broken.tsx"),
    ] {
        assert_both_fail(fixture_name, broken);
    }
}

fn assert_both_fail(fixture_name: &str, broken: &str) {
    let root = category_fixture("react-traits-usages", fixture_name);
    let target = "src/Button.tsx#Button";
    let options = json!({ "root": root, "target": target });
    let request = json!({
        "root": root,
        "reports": [{ "type": "reactUsages", "target": target }]
    });

    let standalone =
        crate::react_usages_json_impl(crate::options::test_json_arg(options.to_string()))
            .expect_err("standalone");
    let prepared = analyze_project_json_impl(crate::options::test_json_arg(request.to_string()))
        .expect_err("prepared");

    for error in [&standalone.reason, &prepared.reason] {
        assert!(error.starts_with("failed to parse "), "{error}");
        assert!(error.contains(broken), "{error}");
    }
}

#[test]
fn prepared_react_usages_of_a_broken_target_match_standalone() {
    let options = json!({
        "root": category_fixture("react-traits-usages", "broken-target"),
        "targets": ["src/**/*.tsx"],
        "target": "lib/Broken.tsx",
    });
    let standalone = parse_json(
        crate::react_usages_json_impl(crate::options::test_json_arg(options.to_string())).unwrap(),
    );
    let output = analyze_project_json_impl(crate::options::test_json_arg(
        json!({
            "root": options["root"],
            "reports": [{
                "type": "reactUsages",
                "targets": options["targets"],
                "target": options["target"],
            }]
        })
        .to_string(),
    ))
    .unwrap();

    assert_eq!(report_results(&output), std::slice::from_ref(&standalone));
    assert_eq!(standalone["callsites"][0]["file"], "src/Page.tsx");
    assert_eq!(standalone["propTypes"], json!([]));
    assert_eq!(standalone["propTypesError"], "cannot parse the file");
}
