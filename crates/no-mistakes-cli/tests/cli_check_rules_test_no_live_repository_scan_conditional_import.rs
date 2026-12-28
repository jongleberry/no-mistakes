use serde_json::Value;

fn cases() -> Vec<(&'static str, std::path::PathBuf, std::path::PathBuf)> {
    [
        "json-and-css",
        "unknown-offset-external",
        "unknown-offset-local",
    ]
    .into_iter()
    .map(|name| {
        let root = crate::check_json_snapshot::rules_path(
            "test-no-live-repository-scan",
            "conditional-import",
            name,
        );
        (name, root.clone(), root.join(".no-mistakes.yml"))
    })
    .collect()
}

fn advisory_message(report: &Value, name: &str) -> String {
    report[name]["report"]["advisories"][0]["message"]
        .as_str()
        .unwrap_or("")
        .to_string()
}

#[test]
fn conditional_import_check_json_snapshot() {
    let cases = cases();
    let report = crate::check_json_snapshot::assert_saved_fixture_report(
        "test_no_live_repository_scan_conditional_import",
        &cases,
        &[],
        &[],
    );
    let named = advisory_message(&report, "json-and-css");
    assert!(named.contains("setup.mts:"), "{named}");
    assert!(named.contains("only inside a conditional"), "{named}");
    let external = advisory_message(&report, "unknown-offset-external");
    assert!(external.contains("only inside a conditional"), "{external}");
    let local = advisory_message(&report, "unknown-offset-local");
    assert!(!local.contains("only inside a conditional"), "{local}");
    assert!(!local.contains("setup.mts:"), "{local}");
}

#[path = "cli_check_rules_test_no_live_repository_scan_dual_export.rs"]
mod dual_export;

#[test]
fn bun_live_scan_execution_order() {
    let root =
        crate::check_json_snapshot::rules_path("test-no-live-repository-scan", "bun-runtime", "");
    let invalid = root.with_file_name("bun-invalid");
    let report = crate::check_json_snapshot::assert_saved_fixture_report(
        "bun_live_scan_execution_order",
        &[
            ("invalid", invalid.clone(), invalid.join(".no-mistakes.yml")),
            ("all", root.clone(), root.join(".no-mistakes.yml")),
            ("mocked", root.clone(), root.join("ignore.yml")),
        ],
        &[],
        &[],
    );
    let findings = report["all"]["report"]["rules"].as_array().unwrap();
    let locations: Vec<_> = findings
        .iter()
        .map(|finding| {
            (
                finding["file"].as_str().unwrap(),
                finding["line"].as_u64().unwrap(),
            )
        })
        .collect();
    assert_eq!(
        locations,
        [
            ("before.ts", 2),
            ("conditional.test.ts", 1),
            ("control.ts", 2),
            ("eager.ts", 2),
            ("early.ts", 2),
            ("maybe.test.ts", 1)
        ]
    );
    assert_eq!(report["mocked"]["exitCode"], 0);
}

#[test]
fn bun_live_scan_preload_order() {
    let root =
        crate::check_json_snapshot::rules_path("test-no-live-repository-scan", "bun-preload", "");
    let unknown = root.with_file_name("bun-preload-unknown");
    let report = crate::check_json_snapshot::assert_saved_fixture_report(
        "bun_live_scan_preload_order",
        &[
            ("ordered", root.clone(), root.join(".no-mistakes.yml")),
            ("unknown", unknown.clone(), unknown.join(".no-mistakes.yml")),
        ],
        &[],
        &[],
    );
    let scans: Vec<_> = report["ordered"]["report"]["rules"]
        .as_array()
        .unwrap()
        .iter()
        .map(|row| row["file"].as_str().unwrap())
        .collect();
    assert_eq!(scans, ["initialized.ts", "scan.ts"]);
    assert_eq!(
        report["unknown"]["report"]["rules"][0]["target"],
        "unanalyzable"
    );
}
