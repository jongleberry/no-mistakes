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
            vec!["src/BarrelPage.tsx", "src/JsPage.js", "src/TsxPage.tsx"],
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
