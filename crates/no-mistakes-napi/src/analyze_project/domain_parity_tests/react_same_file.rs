// Components that a file does not export are followed the same way by the
// separate call and the batch.

#[test]
fn react_reports_follow_components_of_the_same_file_both_ways() {
    let options = json!({ "targets": ["app/**/page.tsx"], "assertNoFetch": true });
    let findings = same_both_ways(
        "react-same-file-child",
        "reactCheck",
        crate::react_check_json_impl,
        options.clone(),
    );
    let failed: std::collections::BTreeSet<&str> = findings
        .as_array()
        .unwrap()
        .iter()
        .map(|finding| finding["file"].as_str().unwrap())
        .collect();
    assert_eq!(
        failed.into_iter().collect::<Vec<_>>(),
        [
            "app/alias/page.tsx",
            "app/chain/page.tsx",
            "app/collision/page.tsx",
            "app/default-name/page.tsx",
            "app/dynamic/page.tsx",
            "app/element/page.tsx",
            "app/helper/page.tsx",
            "app/lazy/page.tsx",
            "app/wrapped/page.tsx",
        ]
    );
    let components = same_both_ways(
        "react-same-file-child",
        "reactAnalyze",
        crate::react_analyze_json_impl,
        options,
    );
    let collision = components
        .as_array()
        .unwrap()
        .iter()
        .find(|component| component["file"] == "app/collision/page.tsx" && component["name"] == "default")
        .unwrap();
    assert_eq!(collision["children"][0]["name"], "Header (local)");
}
