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
    let mut callers: Vec<_> = standalone["productionCallers"]
        .as_array()
        .unwrap()
        .iter()
        .map(|entry| {
            (
                entry["file"].as_str().unwrap(),
                entry["symbol"].as_str().unwrap_or("<file>"),
            )
        })
        .collect();
    callers.sort_unstable();
    assert_eq!(
        callers,
        [
            ("array.ts", "<file>"),
            ("array.ts", "list"),
            ("array.ts", "sibling"),
            ("awaited.ts", "<file>"),
            ("awaited.ts", "own"),
            ("b.ts", "run"),
            ("block.ts", "<file>"),
            ("block.ts", "own"),
            ("block.ts", "sibling"),
            ("both.ts", "<file>"),
            ("both.ts", "copy"),
            ("both.ts", "list"),
            ("both.ts", "sibling"),
            ("branch.ts", "<file>"),
            ("branch.ts", "own"),
            ("branch.ts", "sibling"),
            ("c.ts", "start"),
            ("chain.ts", "<file>"),
            ("chain.ts", "list"),
            ("chain.ts", "sibling"),
            ("conditional.ts", "<file>"),
            ("conditional.ts", "own"),
            ("destructured.ts", "<file>"),
            ("destructured.ts", "own"),
            ("direct.ts", "<file>"),
            ("direct.ts", "own"),
            ("function.ts", "<file>"),
            ("function.ts", "own"),
            ("local.ts", "forwarded"),
            ("mixed.ts", "fallback"),
            ("mixed.ts", "initialized"),
            ("nested.ts", "<file>"),
            ("nested.ts", "own"),
            ("private.ts", "alias"),
            ("private.ts", "read"),
            ("property.ts", "<file>"),
            ("property.ts", "box"),
            ("property.ts", "sibling"),
            ("template.ts", "<file>"),
            ("template.ts", "own"),
            ("use.ts", "actual"),
        ]
    );
}
