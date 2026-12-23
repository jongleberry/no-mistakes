#[test]
fn prepared_react_usages_resolve_imports_like_standalone() {
    for (fixture_name, target, tsconfig) in [
        ("imports", "src/Button.tsx#Button", None),
        ("imports", "src/Card.tsx#default", None),
        ("imports", "packages/ui/src/Badge.tsx#Badge", None),
        ("imports", "src/Button.tsx#Button", Some("tsconfig.json")),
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
        assert_eq!(report_results(&output).remove(0), standalone, "{target}");
    }
}
