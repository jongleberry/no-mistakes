#[test]
fn signature_impact_skips_calls_to_shadowing_local_functions() {
    let out = run_capture(impact_file_args("shadow.mts", "start", Format::Json));
    let report: serde_json::Value = serde_json::from_str(&out).unwrap();
    let callers = report["productionCallers"].as_array().unwrap();
    assert_eq!(callers.len(), 1, "{callers:?}");
    assert_eq!(callers[0]["symbol"], "runner");
}
