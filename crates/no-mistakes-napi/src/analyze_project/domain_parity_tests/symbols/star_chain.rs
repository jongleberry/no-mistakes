#[test]
fn signature_impact_follows_intermediate_star_barrels_in_both_paths() {
    let root = analysis_fixture("tests-impact-symbol").join("star-chain");
    let outer = &["namespace.test.mts", "outer.test.mts", "renamed.test.mts"][..];
    let middle = [&["middle.test.mts"][..], outer].concat();
    let inner = [&["inner.test.mts"][..], &middle].concat();
    for (file, expected) in [
        ("outer.mts", outer),
        ("middle.mts", &middle),
        ("inner.mts", &inner),
        ("second.mts", &["second.test.mts"]),
        ("third.mts", &["second.test.mts", "third.test.mts"]),
        (
            "first.mts",
            &["first.test.mts", "second.test.mts", "third.test.mts"],
        ),
        ("self.mts", &["self.test.mts"]),
        ("fork.mts", &["diamond.test.mts", "fork.test.mts"]),
        ("right.mts", &["diamond.test.mts", "fork.test.mts"]),
    ] {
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
