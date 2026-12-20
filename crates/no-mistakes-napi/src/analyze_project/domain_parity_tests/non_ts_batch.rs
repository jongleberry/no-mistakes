#[test]
fn mixed_batch_reuses_language_extractions_and_guards_effects() {
    let root = non_ts_symbols_root();
    let (batch, counts) = non_ts_batch_reports(
        &root,
        json!([
            { "type": "symbols", "files": ["rustpkg/src/greeter.rs"], "kinds": ["function"] },
            { "type": "callSites", "file": "rustpkg/src/greeter.rs", "exportName": "format_greeting" },
            { "type": "symbols", "files": ["rustpkg/src/greeter.rs"], "mode": "signature-impact", "symbol": "format_greeting" },
            { "type": "symbols", "files": ["swift/Sources/App/Greeter.swift"], "kinds": ["macro"] },
            { "type": "callSites", "file": "swift/Sources/App/Greeter.swift", "exportName": "formatGreeting" },
            { "type": "symbols", "files": ["dotnet/App/Greeter.cs"], "kinds": ["delegate"] },
            { "type": "callSites", "file": "dotnet/App/Greeter.cs", "exportName": "FormatGreeting" },
            { "type": "symbols", "files": ["ts/entry.ts"] },
            { "type": "effects", "kind": "telemetry", "entry": "ts/entry.ts" },
        ]),
    );
    assert_eq!(batch.len(), 9);
    assert_eq!(batch[0]["files"][0]["exports"].as_array().unwrap().len(), 5);
    assert_eq!(batch[3]["files"][0]["exports"][0]["name"], "greetingMacro");
    assert_eq!(
        batch[5]["files"][0]["exports"][0]["name"],
        "GreetingFormatter"
    );
    assert_eq!(batch[8]["callSites"].as_array().unwrap().len(), 1);
    assert_eq!(
        counts[0],
        Some(7),
        "rust files must be extracted once per batch"
    );
    assert_eq!(
        counts[1],
        Some(4),
        "swift files must be extracted once per batch"
    );
    assert_eq!(
        counts[2],
        Some(3),
        "dotnet files must be extracted once per batch"
    );

    let err = analyze_project_json_impl(crate::options::test_json_arg(
        json!({
            "root": &root,
            "reports": [{ "type": "effects", "kind": "telemetry", "entry": "rustpkg/src/lib.rs" }],
        })
        .to_string(),
    ))
    .unwrap_err()
    .reason;
    assert!(
        err.contains("effects only analyzes TypeScript/JavaScript entry files")
            && err.contains("rust"),
        "{err}"
    );
}

#[test]
fn unsupported_language_signature_impact_fails_in_analyze_project() {
    let root = repo_fixture(&["fixtures", "lang-frontends", "language-symbols"]);
    let err = analyze_project_json_impl(crate::options::test_json_arg(
        json!({
            "root": &root,
            "reports": [{
                "type": "symbols",
                "files": ["python/greeter.py"],
                "mode": "signature-impact",
                "symbol": "Greeter",
            }],
        })
        .to_string(),
    ))
    .unwrap_err()
    .reason;
    assert!(err.contains("signature-impact"), "{err}");
    assert!(err.contains("python"), "{err}");
}
