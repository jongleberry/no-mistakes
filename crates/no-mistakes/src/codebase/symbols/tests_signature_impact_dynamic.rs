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
