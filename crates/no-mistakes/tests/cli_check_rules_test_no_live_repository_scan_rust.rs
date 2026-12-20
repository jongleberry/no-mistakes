const RULE: &str = "test-no-live-repository-scan";

#[test]
fn test_no_live_repository_scan_rust_check_json_snapshot() {
    let pass = crate::check_json_snapshot::rules_path(RULE, "rust/pass", "");
    let shared = crate::check_json_snapshot::rules_path(RULE, "rust/shared", "");
    let fail = crate::check_json_snapshot::rules_path(RULE, "rust/fail", "");
    let baseline = crate::check_json_snapshot::rules_path(RULE, "rust/baseline", "");
    let report = crate::check_json_snapshot::assert_saved_fixture_report(
        "test_no_live_repository_scan_rust",
        &[
            ("pass", pass.clone(), pass.join(".no-mistakes.yml")),
            ("shared", shared.clone(), shared.join(".no-mistakes.yml")),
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

#[test]
fn test_no_live_repository_scan_escape_check_json_snapshot() {
    for (name, fixture) in [
        ("rust_macros", "rust/macros"),
        ("rust_extended", "rust/extended"),
        ("symlink_targets", "issue-6881"),
        ("macro_context", "issue-7114"),
        ("shared_suffix", "issue-7097"),
        ("selection_and_command_scope", "issue-7130"),
        ("suffix_choices", "issue-7137"),
    ] {
        let root = crate::check_json_snapshot::rules_path(RULE, fixture, "");
        crate::check_json_snapshot::assert_saved_fixture_report(
            &format!("test_no_live_repository_scan_{name}"),
            &[("scan", root.clone(), root.join(".no-mistakes.yml"))],
            &[],
            &[],
        );
    }
}
