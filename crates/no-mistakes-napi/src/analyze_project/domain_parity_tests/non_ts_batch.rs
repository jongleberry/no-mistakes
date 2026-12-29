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
        Some(11),
        "rust files must be extracted once per batch"
    );
    assert_eq!(
        counts[1],
        Some(9),
        "swift files must be extracted once per batch"
    );
    assert_eq!(
        counts[2],
        Some(10),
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

#[test]
fn batched_symbols_and_signature_impact_accept_checkout_relative_paths() {
    let root = non_ts_symbols_root();
    let cwd_rel = "../../fixtures/lang-frontends/non-ts-symbols/rustpkg/src/greeter.rs";
    let (batch, _) = non_ts_batch_reports(
        &root,
        json!([
            { "type": "symbols", "files": [cwd_rel], "kinds": ["function"] },
            { "type": "symbols", "files": [cwd_rel], "mode": "signature-impact", "symbol": "format_greeting" },
        ]),
    );
    assert_eq!(batch[0]["roots"], json!([cwd_rel]));
    assert_eq!(batch[0]["files"][0]["path"], "rustpkg/src/greeter.rs");
    assert_eq!(
        batch[1]["roots"],
        json!([format!("{cwd_rel}#format_greeting")])
    );
    assert_eq!(batch[1]["definition"]["file"], "rustpkg/src/greeter.rs");

    let missing_err = analyze_project_json_impl(crate::options::test_json_arg(
        json!({
            "root": &root,
            "reports": [{ "type": "symbols", "files": ["rustpkg/src/does_not_exist.rs"] }],
        })
        .to_string(),
    ))
    .unwrap_err()
    .reason;
    assert!(missing_err.contains("not a file:"), "{missing_err}");
}

#[test]
fn language_reports_share_one_extraction_across_interleaved_requests() {
    let root = non_ts_symbols_root();
    let file = "rustpkg/src/greeter.rs";
    let reports = (0..16)
        .flat_map(|_| {
            [
                json!({"type":"callSites","file":file,"exportName":"format_greeting"}),
                json!({"type":"symbols","files":["ts/entry.ts"]}),
                json!({"type":"deadExports","file":file,"names":["unused_greeting"]}),
                json!({"type":"symbols","files":[file]}),
            ]
        })
        .collect();
    let (batch, counts) = non_ts_batch_reports(&root, Value::Array(reports));
    assert_eq!(counts[0], Some(11));
    assert_eq!(batch.len(), 64);
    assert_ne!(batch[1], batch[3]);
    for group in batch.chunks(4) {
        assert_eq!(group, &batch[..4]);
    }
}

#[test]
fn rust_batch_declares_origin_work_before_the_first_report() {
    let root = repo_fixture(&["fixtures", "rust-binding-paths"]);
    let file = "src/parser.rs";
    let ordinary = json!({"type":"symbols","files":[file]});
    let (_, baseline) = non_ts_batch_reports(&root, json!([ordinary]));
    assert_eq!(baseline[3], None);
    let calls = json!({"type":"callSites","file":file,"exportName":"paint"});
    let impact =
        json!({"type":"symbols","files":[file],"mode":"signature-impact","symbol":"paint"});
    let mut traces = None;
    for reports in [
        json!([ordinary, calls]),
        json!([ordinary, impact]),
        json!([ordinary, calls, impact]),
    ] {
        let (batch, counts) = non_ts_batch_reports(&root, reports);
        assert_eq!(counts[0], baseline[0]);
        assert!(counts[3].is_some_and(|n| n > 0));
        assert_eq!(*traces.get_or_insert(counts[3]), counts[3]);
        for result in &batch[1..] {
            assert_eq!(
                result["candidates"][0]["references"][0]["file"],
                "src/screen.rs"
            );
        }
    }
}
