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

#[test]
fn bun_live_scan_gaps_preserve_independent_scans() {
    let cases = [
        "bun-gap",
        "bun-gap-local",
        "bun-gap-batch",
        "bun-gap-missing",
        "bun-gap-preload",
    ]
    .map(|name| {
        let root = crate::check_json_snapshot::rules_path("test-no-live-repository-scan", name, "");
        (name, root.clone(), root.join(".no-mistakes.yml"))
    });
    let report = crate::check_json_snapshot::assert_saved_fixture_report(
        "bun_live_scan_gaps_preserve_independent_scans",
        &cases,
        &[],
        &[],
    );
    for (name, _, _) in cases {
        let case = &report[name];
        assert_eq!(case["exitCode"], 1, "{name}");
        let findings = case["report"]["rules"].as_array().unwrap();
        assert!(
            findings
                .iter()
                .all(|row| row["target"] == "live repository scan"
                    && row["file"].as_str().unwrap().ends_with(".test.ts")),
            "{name}"
        );
        let advisories = case["report"]["advisories"].as_array().unwrap();
        if name == "bun-gap" {
            assert!(advisories.is_empty());
        } else if name == "bun-gap-preload" {
            assert_eq!(advisories.len(), 3);
            assert_eq!(advisories[0]["file"], "helper.test.ts");
            assert_eq!(advisories[1]["file"], "initializer.test.ts");
            assert_eq!(advisories[2]["file"], "mixed.test.ts");
        } else {
            assert_eq!(advisories.len(), findings.len(), "{name}");
        }
    }
}

#[test]
fn bun_live_scan_loads_and_factory_users() {
    let cases = [
        "bun-load-order",
        "bun-preload-factory",
        "bun-helper-load",
        "bun-phases",
        "bun-import-order",
        "bun-factory-helper",
        "bun-group-order",
        "bun-reverse-order",
    ]
    .map(|name| {
        let root = crate::check_json_snapshot::rules_path("test-no-live-repository-scan", name, "");
        (name, root.clone(), root.join(".no-mistakes.yml"))
    });
    let report = crate::check_json_snapshot::assert_saved_fixture_report(
        "bun_live_scan_loads_and_factory_users",
        &cases,
        &[],
        &[],
    );
    assert_eq!(
        report["bun-preload-factory"]["report"]["rules"][0]["target"],
        "unanalyzable"
    );
    assert_eq!(
        report["bun-helper-load"]["report"]["rules"][0]["target"],
        "unanalyzable"
    );
    assert_eq!(report["bun-load-order"]["exitCode"], 0);
    for name in ["bun-phases", "bun-import-order"] {
        let rows = report[name]["report"]["rules"].as_array().unwrap();
        let live: Vec<_> = rows
            .iter()
            .filter(|r| r["target"] == "live repository scan")
            .map(|r| r["file"].as_str().unwrap())
            .collect();
        assert_eq!(live, ["before.ts", "early.ts", "static.ts"]);
        assert_eq!(
            rows.iter()
                .filter(|r| r["target"] == "unanalyzable")
                .count(),
            1
        );
    }
    let users = report["bun-factory-helper"]["report"]["rules"]
        .as_array()
        .unwrap();
    assert_eq!(users.len(), 4);
    assert!(users.iter().all(|r| r["target"] == "unanalyzable"));
    for name in ["bun-group-order", "bun-reverse-order"] {
        let case = &report[name];
        assert_eq!(case["exitCode"], 1);
        assert_eq!(case["report"]["rules"][0]["target"], "unanalyzable");
        assert_eq!(case["report"]["advisories"][0]["file"], "scanner.ts");
    }
}

#[test]
fn bun_live_scan_export_identity() {
    let name = "bun-export-identity";
    let root = crate::check_json_snapshot::rules_path("test-no-live-repository-scan", name, "");
    let report = crate::check_json_snapshot::assert_saved_fixture_report(
        "bun_live_scan_export_identity",
        &[(name, root.clone(), root.join(".no-mistakes.yml"))],
        &[],
        &[],
    );
    let rows = report[name]["report"]["rules"].as_array().unwrap();
    let findings: Vec<_> = rows
        .iter()
        .map(|row| {
            (
                row["file"].as_str().unwrap(),
                row["target"].as_str().unwrap(),
            )
        })
        .collect();
    assert_eq!(
        findings,
        [
            ("getter.test.ts", "unanalyzable"),
            ("partial.ts", "live repository scan"),
            ("partial.ts", "live repository scan"),
        ]
    );
}

#[test]
fn bun_local_after_preload() {
    let name = "bun-local-after-preload";
    let root = crate::check_json_snapshot::rules_path("test-no-live-repository-scan", name, "");
    let report = crate::check_json_snapshot::assert_saved_fixture_report(
        "bun_local_after_preload",
        &[(name, root.clone(), root.join(".no-mistakes.yml"))],
        &[],
        &[],
    );
    let rows = report[name]["report"]["rules"].as_array().unwrap();
    let lines: Vec<_> = rows
        .iter()
        .map(|row| {
            assert_eq!(row["target"], "live repository scan");
            row["line"].as_u64().unwrap()
        })
        .collect();
    // Only the two timely replacements (direct and through a helper) cut calls.
    assert_eq!(lines, [5, 6, 7, 8, 9]);
}

#[test]
fn bun_registration_order() {
    let name = "bun-registration-order";
    let root = crate::check_json_snapshot::rules_path("test-no-live-repository-scan", name, "");
    let report = crate::check_json_snapshot::assert_saved_fixture_report(
        "bun_registration_order",
        &[(name, root.clone(), root.join(".no-mistakes.yml"))],
        &[],
        &[],
    );
    let rows = report[name]["report"]["rules"].as_array().unwrap();
    assert_eq!(rows.len(), 3);
    for (row, line) in rows.iter().zip(3..=5) {
        assert_eq!(row["line"], line);
        assert_eq!(row["target"], "live repository scan");
    }
}

#[test]
fn bun_opaque_registration() {
    let cases = [
        "bun-opaque-isolated",
        "bun-opaque-override",
        "bun-opaque-registration",
        "bun-opaque-preload-first",
        "bun-opaque-preload-last",
        "bun-opaque-preload-scoped",
    ]
    .map(|name| {
        let root = crate::check_json_snapshot::rules_path("test-no-live-repository-scan", name, "");
        (name, root.clone(), root.join(".no-mistakes.yml"))
    });
    let report = crate::check_json_snapshot::assert_saved_fixture_report(
        "bun_opaque_registration",
        &cases,
        &[],
        &[],
    );
    for (name, _, _) in cases {
        let rows = report[name]["report"]["rules"].as_array().unwrap();
        let (count, target) = match name {
            "bun-opaque-isolated" => (3, "live repository scan"),
            "bun-opaque-preload-last" => (0, "unanalyzable"),
            "bun-opaque-registration" => (6, "unanalyzable"),
            "bun-opaque-override" => (2, "unanalyzable"),
            _ => (1, "unanalyzable"),
        };
        assert_eq!(rows.len(), count, "{name}");
        assert!(rows.iter().all(|row| row["target"] == target), "{name}");
    }
}

#[test]
fn bun_later_literal() {
    let cases = ["bun-later-literal", "bun-later-literal-preload"].map(|name| {
        let root = crate::check_json_snapshot::rules_path("test-no-live-repository-scan", name, "");
        (name, root.clone(), root.join(".no-mistakes.yml"))
    });
    let report = crate::check_json_snapshot::assert_saved_fixture_report(
        "bun_later_literal",
        &cases,
        &[],
        &[],
    );
    let rows = report["bun-later-literal"]["report"]["rules"]
        .as_array()
        .unwrap();
    assert!(rows.iter().all(|row| row["target"] == "unanalyzable"));
    assert_eq!(
        rows.iter()
            .map(|row| row["file"].as_str().unwrap())
            .collect::<Vec<_>>(),
        [
            "conditional.test.ts",
            "hooks.test.ts",
            "other.test.ts",
            "repeated.test.ts",
            "shared-hook.test.ts",
            "suites.test.ts",
        ]
    );
    assert!(report["bun-later-literal-preload"]["report"]["rules"]
        .as_array()
        .unwrap()
        .is_empty());
}
