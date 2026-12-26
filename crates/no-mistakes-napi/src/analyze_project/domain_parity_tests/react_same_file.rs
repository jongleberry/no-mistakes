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

// Components that a file does not export are followed the same way by the
// separate call and the batch.

#[test]
fn react_reports_follow_components_of_the_same_file_both_ways() {
    // Every page but `unread`, which has a test of its own below.
    let targets = [
        "alias",
        "chain",
        "clean",
        "collision",
        "default-name",
        "dynamic",
        "element",
        "helper",
        "lazy",
        "template-dynamic",
        "template-lazy",
        "wrapped",
    ]
    .map(|page| format!("app/{page}/page.tsx"));
    let options = json!({ "targets": targets, "assertNoFetch": true });
    let findings = same_both_ways(
        "react-same-file-child",
        "reactCheck",
        crate::react_check_json_impl,
        options,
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
            "app/template-dynamic/page.tsx",
            "app/template-lazy/page.tsx",
            "app/wrapped/page.tsx",
        ]
    );
    let components = same_both_ways(
        "react-same-file-child",
        "reactAnalyze",
        crate::react_analyze_json_impl,
        json!({ "targets": targets }),
    );
    let collision = components
        .as_array()
        .unwrap()
        .iter()
        .find(|component| component["file"] == "app/collision/page.tsx" && component["name"] == "default")
        .unwrap();
    assert_eq!(collision["children"][0]["name"], "Header (local)");
}

#[test]
fn react_check_rejects_an_unread_file_below_a_child_that_is_not_exported() {
    let root = category_fixture("nextjs-fetches", "react-same-file-child");
    let call = crate::react_check_json_impl as Call;
    let mut options = json!({ "targets": ["app/unread/page.tsx"], "assertNoFetch": true });
    let alone = separate(call, &root, &options).unwrap_err().reason.clone();
    assert!(alone.contains("ui/Broken.tsx"), "{alone}");
    let batch = batched(&root, "reactCheck", &options).unwrap_err().reason.clone();
    assert_eq!(batch, alone);

    options["includeDiagnostics"] = json!(true);
    let report = same_both_ways("react-same-file-child", "reactCheck", call, options);
    assert_eq!(unread(&report), ["ui/Broken.tsx"]);
}

#[test]
fn default_exported_helper_fetch_matches_standalone_and_batch() {
    let root = category_fixture("react-traits-components", "default-helper-fetch");
    let options = json!({
        "root": root,
        "targets": ["src/Ledger.tsx", "src/LazyLedger.tsx"],
        "assertNoFetch": true,
    });
    let standalone = parse_json(
        crate::react_check_json_impl(crate::options::test_json_arg(options.to_string())).unwrap(),
    );
    let request = json!({
        "root": root,
        "reports": [{
            "type": "reactCheck",
            "targets": ["src/Ledger.tsx", "src/LazyLedger.tsx"],
            "assertNoFetch": true,
        }],
    });
    let output =
        analyze_project_json_impl(crate::options::test_json_arg(request.to_string())).unwrap();
    assert_eq!(report_results(&output), std::slice::from_ref(&standalone));
    let pairs: Vec<_> = standalone
        .as_array()
        .unwrap()
        .iter()
        .map(|row| {
            (
                row["file"].as_str().unwrap(),
                row["component"].as_str().unwrap(),
            )
        })
        .collect();
    assert_eq!(
        pairs,
        [
            ("src/LazyLedger.tsx", "default"),
            ("src/Ledger.tsx", "default"),
            ("src/Ledger.tsx", "LedgerPanel"),
        ]
    );
}

#[test]
fn prepared_react_usages_outside_facts_keeps_exported_prop_types() {
    let root = category_fixture("react-traits-usages", "outside-prepared-props").join("app");
    let target = "../shared/Badge.tsx#Badge";
    let options = json!({ "root": root, "target": target });
    let standalone = parse_json(
        crate::react_usages_json_impl(crate::options::test_json_arg(options.to_string())).unwrap(),
    );
    let request = json!({
        "root": root,
        "reports": [
            { "type": "reactUsages", "target": target },
            { "type": "reactUsages", "target": target },
            { "type": "reactUsages", "target": "Plain.tsx" },
        ],
    });
    let output =
        analyze_project_json_impl(crate::options::test_json_arg(request.to_string())).unwrap();
    let results = report_results(&output);
    assert_eq!(standalone["propTypes"], json!(["BadgeProps", "BadgeTone"]));
    assert!(standalone.get("incompleteFiles").is_none());
    assert_eq!(results[0], standalone);
    assert_eq!(results[1], standalone);
    assert!(results[2].get("incompleteFiles").is_none());
}
