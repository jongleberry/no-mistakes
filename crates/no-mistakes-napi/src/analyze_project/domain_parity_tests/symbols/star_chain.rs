#[test]
fn signature_impact_follows_intermediate_star_barrels_in_both_paths() {
    let root = analysis_fixture("tests-impact-symbol").join("star-chain");
    for file in ["inner.mts", "middle.mts", "outer.mts"] {
        let standalone = parse_json(
            crate::symbols_json_impl(json!({
                "root": root, "files": [file], "mode": "signature-impact", "symbol": "read"
            }))
            .unwrap(),
        );
        let batch = analyze_project_json_impl(crate::options::test_json_arg(json!({
            "root": root,
            "reports": [
                {"type": "symbols", "files": [file], "mode": "signature-impact", "symbol": "read"},
                {"type": "dependents", "files": [file]}
            ]
        })))
        .unwrap();
        assert_eq!(report_results(&batch)[0], standalone);
        let mut expected = vec!["namespace.test.mts", "outer.test.mts", "renamed.test.mts"];
        if file == "inner.mts" {
            expected.insert(0, "inner.test.mts");
        }
        for field in ["testCallers", "suggestedTests"] {
            let mut files: Vec<_> = standalone[field]
                .as_array()
                .unwrap()
                .iter()
                .map(|entry| entry["file"].as_str().unwrap())
                .collect();
            files.sort_unstable();
            if field == "testCallers" {
                assert_eq!(files, expected, "{file}: {standalone}");
            } else {
                // Suggestions can also include tests for other namespace members.
                assert!(
                    expected.iter().all(|name| files.contains(name)),
                    "{standalone}"
                );
                assert!(!files.contains(&"bypass.test.mts"));
            }
        }
    }
}
