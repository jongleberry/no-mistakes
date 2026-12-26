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
