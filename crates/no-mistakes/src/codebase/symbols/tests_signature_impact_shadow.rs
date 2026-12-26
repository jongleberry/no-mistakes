#[test]
fn signature_impact_skips_calls_to_shadowing_local_functions() {
    let out = run_capture(impact_file_args("shadow.mts", "start", Format::Json));
    let report: serde_json::Value = serde_json::from_str(&out).unwrap();
    let callers = report["productionCallers"].as_array().unwrap();
    assert_eq!(callers.len(), 1, "{callers:?}");
    assert_eq!(callers[0]["symbol"], "runner");
}

#[test]
fn signature_impact_distinguishes_type_names_from_typeof_value_queries() {
    let out = run_capture(impact_file_args("shadow-types.mts", "Item", Format::Json));
    let report: serde_json::Value = serde_json::from_str(&out).unwrap();
    let callers = report["productionCallers"].as_array().unwrap();
    let names: Vec<_> = callers
        .iter()
        .map(|caller| caller["symbol"].as_str().unwrap())
        .collect();
    assert_eq!(names, ["genuine", "local", "plain"]);
}

#[test]
fn signature_impact_matches_self_bindings_by_declaration() {
    let callers = |symbol| {
        let out = run_capture(impact_file_args("self-binding.mts", symbol, Format::Json));
        let report: serde_json::Value = serde_json::from_str(&out).unwrap();
        report["productionCallers"]
            .as_array()
            .unwrap()
            .iter()
            .map(|caller| caller["symbol"].as_str().map(str::to_owned))
            .collect::<Vec<_>>()
    };
    let item = callers("Item");
    assert_eq!(item.len(), 2, "{item:?}");
    assert!(item.contains(&Some("direct".to_owned())));
    assert!(callers("Other").is_empty());
    assert_eq!(callers("recur"), [Some("recur".to_owned())]);
}

#[test]
fn signature_impact_keeps_named_expression_recursion() {
    let callers = |symbol| {
        let out = run_capture(impact_file_args(
            "shadow-recursion.mts",
            symbol,
            Format::Json,
        ));
        let report: serde_json::Value = serde_json::from_str(&out).unwrap();
        report["productionCallers"].as_array().unwrap().clone()
    };
    let recursive = callers("recur");
    assert_eq!(recursive.len(), 1, "{recursive:?}");
    assert_eq!(recursive[0]["symbol"], "recur");
    assert!(callers("shadow").is_empty());
}
