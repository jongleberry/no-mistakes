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
            ("alias.ts", "<file>"),
            ("alias.ts", "alias"),
            ("alias.ts", "list"),
            ("aliasOnly.ts", "<file>"),
            ("aliasOnly.ts", "alias"),
            ("ambiguous.ts", "<file>"),
            ("ambiguous.ts", "list"),
            ("ambiguous.ts", "s"),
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
            ("callback.ts", "<file>"),
            ("callback.ts", "list"),
            ("chain.ts", "<file>"),
            ("chain.ts", "list"),
            ("chain.ts", "sibling"),
            ("conditional.ts", "<file>"),
            ("conditional.ts", "own"),
            ("deepHelper.ts", "<file>"),
            ("deepHelper.ts", "list"),
            ("deepHelper.ts", "s"),
            ("default.ts", "<file>"),
            ("default.ts", "default"),
            ("default.ts", "list"),
            ("defaultOnly.ts", "<file>"),
            ("defaultOnly.ts", "default"),
            ("destructure.ts", "<file>"),
            ("destructure.ts", "list"),
            ("destructure.ts", "s"),
            ("destructured.ts", "<file>"),
            ("destructured.ts", "own"),
            ("direct.ts", "<file>"),
            ("direct.ts", "own"),
            ("exported.ts", "<file>"),
            ("exported.ts", "list"),
            ("exported.ts", "s"),
            ("factory.ts", "<file>"),
            ("factory.ts", "items"),
            ("function.ts", "<file>"),
            ("function.ts", "own"),
            ("guarded.ts", "<file>"),
            ("guarded.ts", "list"),
            ("helper.ts", "<file>"),
            ("helper.ts", "list"),
            ("helper.ts", "s"),
            ("iife.ts", "<file>"),
            ("iife.ts", "list"),
            ("inside.ts", "<file>"),
            ("inside.ts", "run"),
            ("local.ts", "forwarded"),
            ("localMethod.ts", "<file>"),
            ("localMethod.ts", "list"),
            ("localMethod.ts", "s"),
            ("loop.ts", "<file>"),
            ("loop.ts", "list"),
            ("mixed.ts", "fallback"),
            ("mixed.ts", "initialized"),
            ("nested.ts", "<file>"),
            ("nested.ts", "own"),
            ("nestedCallback.ts", "<file>"),
            ("nestedCallback.ts", "list"),
            ("nestedIife.ts", "<file>"),
            ("nestedIife.ts", "list"),
            ("objectMethod.ts", "<file>"),
            ("objectMethod.ts", "list"),
            ("objectMethod.ts", "s"),
            ("passed.ts", "<file>"),
            ("passed.ts", "list"),
            ("passed.ts", "s"),
            ("private.ts", "alias"),
            ("private.ts", "read"),
            ("property.ts", "<file>"),
            ("property.ts", "box"),
            ("property.ts", "sibling"),
            ("resolved.ts", "<file>"),
            ("resolved.ts", "s"),
            ("shadow.ts", "<file>"),
            ("shadow.ts", "list"),
            ("shadow.ts", "s"),
            ("static.ts", "<file>"),
            ("static.ts", "list"),
            ("staticMethod.ts", "<file>"),
            ("staticMethod.ts", "list"),
            ("staticMethod.ts", "s"),
            ("template.ts", "<file>"),
            ("template.ts", "own"),
            ("topAwait.ts", "<file>"),
            ("topAwait.ts", "list"),
            ("unresolved.ts", "<file>"),
            ("unresolved.ts", "list"),
            ("unresolved.ts", "s"),
            ("use.ts", "actual"),
        ]
    );
}

#[test]
fn signature_impact_preserves_initializer_reads() {
    let root = analysis_fixture("tests-impact-symbol").join("initializer-reads");
    let report = parse_json(
        crate::symbols_json_impl(json!({
            "root": root, "files": ["a.ts"], "mode": "signature-impact", "symbol": "seed"
        }))
        .unwrap(),
    );
    let callers = report["productionCallers"].as_array().unwrap();
    // Main reports the mutated export, the result owner (or the second
    // reader for member access), and any exported initializer result.
    for read in [
        "method",
        "imported",
        "member",
        "callback",
        "iife",
        "computed",
        "spread",
        "nested",
        "staticMethod",
        "objectMethod",
        "helper",
    ] {
        for context in [
            "bare",
            "private",
            "exported",
            "destructured",
            "field",
            "block",
            "enum",
        ] {
            let file = format!("{read}-{context}.ts");
            let mut actual: Vec<_> = callers
                .iter()
                .filter(|entry| entry["file"] == file)
                .map(|entry| entry["symbol"].as_str().unwrap_or("<file>"))
                .collect();
            let mut expected = if read == "member" {
                vec!["<file>", "reset", "store"]
            } else {
                vec!["<file>", "list", "s"]
            };
            if context == "exported" {
                expected.push("n");
            } else if context == "enum" {
                expected.push("E");
            }
            actual.sort_unstable();
            expected.sort_unstable();
            assert_eq!(actual, expected, "{file}");
        }
    }
}
