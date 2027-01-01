#[test]
fn signature_impact_preserves_initializer_owners() {
    let root = analysis_fixture("tests-impact-symbol").join("initializer");
    let standalone = parse_json(
        crate::symbols_json_impl(json!({
            "root": root, "files": ["a.ts"], "mode": "signature-impact", "symbol": "seed"
        }))
        .unwrap(),
    );
    let batch = analyze_project_json_impl(crate::options::test_json_arg(json!({
        "root": root,
        "reports": [
            {"type": "symbols", "files": ["a.ts"], "mode": "signature-impact", "symbol": "seed"},
            {"type": "dependents", "files": ["a.ts"]}
        ]
    })))
    .unwrap();
    assert_eq!(report_results(&batch)[0], standalone);
    let callers: Vec<_> = standalone["productionCallers"]
        .as_array()
        .unwrap()
        .iter()
        .map(|entry| entry["symbol"].as_str().unwrap())
        .collect();
    assert_eq!(
        callers,
        [
            "run",
            "start",
            "forwarded",
            "fallback",
            "initialized",
            "alias",
            "read",
            "actual"
        ]
    );
}
