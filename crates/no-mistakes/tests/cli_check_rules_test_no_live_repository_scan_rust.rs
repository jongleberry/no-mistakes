const RULE: &str = "test-no-live-repository-scan";

#[test]
fn test_no_live_repository_scan_rust_check_json_snapshot() {
    let pass = crate::check_json_snapshot::rules_path(RULE, "rust/pass", "");
    let fail = crate::check_json_snapshot::rules_path(RULE, "rust/fail", "");
    let baseline = crate::check_json_snapshot::rules_path(RULE, "rust/baseline", "");
    let report = crate::check_json_snapshot::assert_saved_fixture_report(
        "test_no_live_repository_scan_rust",
        &[
            ("pass", pass.clone(), pass.join(".no-mistakes.yml")),
            ("fail", fail.clone(), fail.join(".no-mistakes.yml")),
            (
                "baseline",
                baseline.clone(),
                baseline.join(".no-mistakes.yml"),
            ),
        ],
        &[],
        &[],
    );
    assert_eq!(
        report["pass"]["report"]["rules"].as_array().unwrap().len(),
        0
    );
    assert_eq!(
        report["fail"]["report"]["rules"].as_array().unwrap().len(),
        4
    );
    assert_eq!(
        report["baseline"]["report"]["rules"]
            .as_array()
            .unwrap()
            .len(),
        2
    );
}
