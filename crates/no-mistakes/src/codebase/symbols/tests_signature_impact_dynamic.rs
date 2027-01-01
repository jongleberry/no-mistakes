#[test]
fn signature_impact_keeps_dynamic_import_file_callers() {
    let out = run_capture(impact_args("parseDate", Format::Json));
    let v: serde_json::Value = serde_json::from_str(&out).unwrap();

    assert!(v["productionCallers"]
        .as_array()
        .unwrap()
        .iter()
        .any(|entry| {
            entry["file"] == "dynamic-import-caller.mts" && entry.get("symbol").is_none()
        }));
    assert!(v["productionCallers"].as_array().unwrap().iter().any(|entry| {
        entry["file"] == "dynamic-import-barrel-caller.mts" && entry.get("symbol").is_none()
    }));
    assert!(v["productionCallers"].as_array().unwrap().iter().any(|entry| {
        entry["file"] == "dynamic-import-alias-caller.mts" && entry.get("symbol").is_none()
    }));
    assert!(v["productionCallers"].as_array().unwrap().iter().any(|entry| {
        entry["file"] == "dynamic-import-aliased-barrel-caller.mts"
            && entry.get("symbol").is_none()
    }));
    assert!(v["productionCallers"].as_array().unwrap().iter().any(|entry| {
        entry["file"] == "dynamic-import-chained-member-caller.mts"
            && entry.get("symbol").is_none()
    }));
    assert!(v["productionCallers"].as_array().unwrap().iter().any(|entry| {
        entry["file"] == "dynamic-import-export-barrel.mts" && entry.get("symbol").is_none()
    }));
    assert!(v["productionCallers"].as_array().unwrap().iter().any(|entry| {
        entry["file"] == "dynamic-import-namespace-destructure-caller.mts"
            && entry.get("symbol").is_none()
    }));
    assert!(v["suggestedTests"].as_array().unwrap().iter().any(|entry| {
        entry["file"] == "dynamic-import-caller.test.mts"
    }));
    assert!(!v["productionCallers"].as_array().unwrap().iter().any(|entry| {
        entry["file"] == "dynamic-import-unused.mts" && entry.get("symbol").is_none()
    }));
    assert!(!v["productionCallers"].as_array().unwrap().iter().any(|entry| {
        entry["file"] == "dynamic-import-shadowed-member.mts" && entry.get("symbol").is_none()
    }));
    assert!(!v["productionCallers"].as_array().unwrap().iter().any(|entry| {
        entry["file"] == "dynamic-import-other-export-name.mts" && entry.get("symbol").is_none()
    }));
    assert!(!v["productionCallers"].as_array().unwrap().iter().any(|entry| {
        entry["file"] == "dynamic-import-prefix-unused.mts" && entry.get("symbol").is_none()
    }));
    assert!(!v["productionCallers"].as_array().unwrap().iter().any(|entry| {
        entry["file"] == "dynamic-import-alias-prefix-unused.mts" && entry.get("symbol").is_none()
    }));
    assert!(!v["productionCallers"].as_array().unwrap().iter().any(|entry| {
        entry["file"] == "shadowed-import-caller.mts"
            && entry["symbol"] == "shadowedImportedCaller"
    }));
    assert!(!v["suggestedTests"].as_array().unwrap().iter().any(|entry| {
        entry["file"] == "dynamic-import-unused.test.mts"
    }));
    assert!(!v["suggestedTests"].as_array().unwrap().iter().any(|entry| {
        entry["file"] == "dynamic-import-test-unused.test.mts"
    }));
}

#[test]
fn signature_impact_keeps_real_calls_beside_side_effect_imports() {
    let out = run_capture(impact_file_args("side-effects/source.mts", "measure", Format::Json));
    let report: serde_json::Value = serde_json::from_str(&out).unwrap();
    let callers: Vec<_> = report["productionCallers"]
        .as_array()
        .unwrap()
        .iter()
        .map(|entry| (entry["file"].as_str().unwrap(), entry["symbol"].as_str()))
        .collect();
    assert_eq!(
        callers,
        [
            ("side-effects/middle.mts", Some("wrapper")),
            ("side-effects/mixed.mts", Some("real")),
        ],
        "{out}"
    );
    assert_eq!(report["testCallers"], serde_json::json!([]), "{out}");
}

#[test]
fn signature_impact_keeps_independent_reads_of_mocked_modules() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/napi/signature-selected-reads")
        .canonicalize()
        .unwrap();
    let callers = |file, symbol: &str, field: &str| {
        let mut args = args_for(&root, vec![file], Format::Json);
        args.mode = SymbolsMode::SignatureImpact;
        args.symbol = Some(symbol.to_string());
        let report: serde_json::Value = serde_json::from_str(&run_capture(args)).unwrap();
        report[field].as_array().unwrap().iter()
            .map(|entry| entry["file"].as_str().unwrap().to_string())
            .collect::<std::collections::BTreeSet<_>>()
    };
    let tests = callers("b.ts", "run", "testCallers");
    for method in ["mock", "doMock"] {
        assert!(!tests.contains(&format!("{method}-stub.test.ts")));
        for usage in ["actual", "original", "string"] {
            assert!(tests.contains(&format!("{method}-{usage}.test.ts")));
        }
    }
    assert!(!tests.contains("spy.test.ts"));
    assert!(callers("b.ts", "skip", "testCallers").contains("spy.test.ts"));
    let wrappers = callers("a.ts", "seed", "productionCallers");
    assert!(!wrappers.contains("other.ts"));
    for path in ["direct.ts", "alias.ts", "namespace.ts", "indexed.ts"] {
        assert!(wrappers.contains(path));
    }
}
