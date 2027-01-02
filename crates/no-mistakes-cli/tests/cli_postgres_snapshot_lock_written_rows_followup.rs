use super::check_json_snapshot::{assert_saved_fixture_report, rules_path};

const RULE: &str = "postgres-lock-written-rows-only";

#[test]
fn postgres_caller_options_followup_check_json_snapshot() {
    let root = rules_path(RULE, "fixture", "caller-options-followup");
    let report = assert_saved_fixture_report(
        "postgres_caller_options_followup",
        &[
            (
                "with_options",
                root.clone(),
                rules_path(RULE, "configs", "caller-options-followup.yml"),
            ),
            (
                "without_options",
                root,
                rules_path(RULE, "configs", "caller-options-followup-no-options.yml"),
            ),
        ],
        &[],
        &[],
    );
    let findings = report["with_options"]["report"]["rules"]
        .as_array()
        .unwrap();
    assert!(!findings
        .iter()
        .any(|finding| finding["file"] == "src/called.ts"));
    assert!(findings
        .iter()
        .any(|finding| finding["file"] == "src/reassigned.ts"
            && finding["line"] == 8
            && finding["target"] == "unanalyzable"
            && finding["sourceLine"] == "await lockReassigned({ query: tx });"));
    for label in ["with_options", "without_options"] {
        let findings = report[label]["report"]["rules"].as_array().unwrap();
        for line in [8, 12] {
            assert!(
                findings
                    .iter()
                    .any(|finding| finding["file"] == "src/mixed-direct.ts"
                        && finding["line"] == line
                        && finding["target"] == "unanalyzable"),
                "{label}: {findings:?}"
            );
        }
        assert!(!findings
            .iter()
            .any(|finding| finding["file"] == "src/mixed-direct.ts"
                && [3, 7, 13].contains(&finding["line"].as_u64().unwrap())));
        for (file, line) in [
            ("src/uncalled.ts", 3),
            ("src/uncalled.ts", 6),
            ("src/uncalled.ts", 9),
            ("src/anonymous.ts", 3),
            ("src/exported.ts", 3),
            ("src/exported.ts", 6),
            ("src/exported.ts", 9),
        ] {
            assert!(
                findings.iter().any(|finding| finding["file"] == file
                    && finding["line"] == line
                    && finding["target"] == "row-lock-outside-transaction"),
                "{label}: {findings:?}"
            );
        }
    }
}

#[test]
fn postgres_caller_options_binding_parity_check_json_snapshot() {
    let root = rules_path(RULE, "fixture", "caller-options-followup");
    let report = assert_saved_fixture_report(
        "postgres_caller_options_binding_parity",
        &[
            (
                "with_options",
                root.clone(),
                rules_path(RULE, "configs", "caller-options-binding.yml"),
            ),
            (
                "without_options",
                root,
                rules_path(RULE, "configs", "caller-options-binding-no-options.yml"),
            ),
        ],
        &[],
        &[],
    );
    assert_eq!(report["with_options"], report["without_options"]);
    let findings = report["with_options"]["report"]["rules"]
        .as_array()
        .unwrap();
    assert_eq!(findings.len(), 1, "{findings:?}");
    assert_eq!(findings[0]["file"], "src/binding.ts");
    assert_eq!(findings[0]["line"], 3);
    assert_eq!(findings[0]["target"], "row-lock-outside-transaction");
}

#[test]
fn issue_4768_placement_checks_snapshot() {
    let cases = [
        ("statement-locks", "statement-locks", ".no-mistakes.yml"),
        ("guard-only", "statement-locks", "guard-only.yml"),
        ("trigger-only", "trigger-only", ".no-mistakes.yml"),
        ("embedded-only", "trigger-only", "embedded-only.yml"),
        ("mixed-trigger-applications", "trigger-only", "mixed.yml"),
        (
            "trigger-only-stale-allow",
            "trigger-only",
            "stale-allow.yml",
        ),
    ]
    .map(|(name, fixture, config)| {
        let root = rules_path(RULE, "fixture", fixture);
        (name, root.clone(), root.join(config))
    });
    let report = assert_saved_fixture_report("postgres_lock_placement_4768", &cases, &[], &[]);
    assert!(report["trigger-only-stale-allow"]["report"]["advisories"]
        .as_array()
        .unwrap()
        .iter()
        .any(|finding| finding["rule"] == "unused-allow-entry"));
    assert!(report["trigger-only"]["report"]["rules"]
        .as_array()
        .unwrap()
        .iter()
        .any(
            |finding| finding["target"] == "row-lock-in-trigger-function"
                && finding["file"] == "db/schema.sql"
        ));
    assert_eq!(
        report["embedded-only"]["report"]["rules"][0]["target"],
        "unanalyzable"
    );
    let mixed = report["mixed-trigger-applications"]["report"]["rules"]
        .as_array()
        .unwrap();
    assert!(mixed.iter().any(|finding| {
        finding["target"] == "row-lock-in-trigger-function" && finding["file"] == "db/schema.sql"
    }));
}

#[test]
fn issue_4768_lock_placement_edges_5154_snapshot() {
    let cases = [
        (
            "statement-lock-edges",
            "statement-lock-edges",
            ".no-mistakes.yml",
        ),
        (
            "trigger-value-edges",
            "trigger-value-edges",
            ".no-mistakes.yml",
        ),
        (
            "trigger-source-lines",
            "trigger-source-lines",
            ".no-mistakes.yml",
        ),
        (
            "legacy-row-security",
            "legacy-row-security",
            ".no-mistakes.yml",
        ),
        ("guard-fail", "statement-lock-edges", "guard-fail.yml"),
        (
            "catalog-versions",
            "statement-lock-edges",
            "catalog-versions.yml",
        ),
        (
            "partial-trigger-audit",
            "trigger-only",
            "incomplete-audit.yml",
        ),
    ]
    .map(|(name, fixture, config)| {
        let root = rules_path(RULE, "fixture", fixture);
        (name, root.clone(), root.join(config))
    });
    let report = assert_saved_fixture_report("postgres_lock_placement_5154", &cases, &[], &[]);

    let lines = |case: &str, target: &str| {
        let mut lines: Vec<_> = report[case]["report"]["rules"]
            .as_array()
            .expect("successful check report")
            .iter()
            .filter(|finding| finding["target"] == target)
            .map(|finding| finding["line"].as_u64().expect("finding line"))
            .collect();
        lines.sort_unstable();
        lines
    };
    assert_eq!(
        lines("statement-lock-edges", "guard-exists-lock"),
        [
            5, 13, 16, 18, 19, 20, 25, 27, 30, 31, 33, 35, 37, 39, 40, 43, 45, 47, 48, 50, 53, 55,
            57, 59, 60, 61, 62, 63, 64, 65, 66, 67, 68, 70, 71, 73, 75, 76, 77, 78, 80, 81, 82, 83,
            85, 86, 88, 90, 91, 92, 95, 96, 97, 99, 100, 103, 104, 105, 106, 107,
        ]
    );
    assert_eq!(
        lines("statement-lock-edges", "redundant-subquery-lock"),
        [21, 23, 24, 26, 87]
    );
    assert_eq!(
        lines("statement-lock-edges", "prelock-to-read-prior-value"),
        [34, 36, 38, 41, 42, 44, 46, 49, 51, 52, 54, 56, 72, 79, 93, 101]
    );
    assert_eq!(
        lines("trigger-value-edges", "row-lock-in-trigger-function"),
        [10, 11, 12, 13, 14, 16, 19, 22, 23, 24, 26, 29, 30, 47, 48, 52]
    );
    assert_eq!(
        lines("trigger-source-lines", "row-lock-in-trigger-function"),
        [
            5, 6, 7, 10, 18, 24, 25, 35, 36, 39, 41, 55, 59, 65, 66, 76, 80, 96, 97, 109, 118, 122,
            123, 132, 136, 150, 156, 157, 161, 162, 171, 184, 194, 195, 204, 216, 217, 220, 221,
            224, 225, 226, 240, 253, 260, 276, 285, 287, 301, 304, 308
        ]
    );
    assert_eq!(lines("legacy-row-security", "guard-exists-lock"), [3, 4, 5]);
    assert!(lines("legacy-row-security", "redundant-subquery-lock").is_empty());
    assert!(lines("legacy-row-security", "prelock-to-read-prior-value").is_empty());
    assert_eq!(lines("guard-fail", "guard-exists-lock"), [3, 4]);
    assert!(report["guard-fail"]["report"]["advisories"]
        .as_array()
        .unwrap()
        .is_empty());
    assert_eq!(
        lines("catalog-versions", "redundant-subquery-lock"),
        [5, 22, 92]
    );
    assert_eq!(
        lines("catalog-versions", "guard-exists-lock"),
        [10, 15, 30, 32, 39, 45, 54, 61, 66, 78, 87, 99]
    );
    assert_eq!(
        lines("partial-trigger-audit", "row-lock-in-trigger-function"),
        [3, 3]
    );
    let audit = report["partial-trigger-audit"]["report"]["advisories"]
        .as_array()
        .unwrap();
    assert_eq!(audit.len(), 1);
    assert_eq!(audit[0]["target"], "allow[2]");
}

#[test]
fn issue_4768_annotation_claims_lock_snapshot() {
    let root = rules_path(RULE, "fixture", "annotation-claims-lock");
    let cases = [
        ("fail", root.clone(), root.join(".no-mistakes.yml")),
        ("advise", root.clone(), root.join("advisory.yml")),
    ];
    let report = assert_saved_fixture_report(
        "postgres_lock_written_rows_annotation_claims_lock",
        &cases,
        &[],
        &[],
    );
    let fail_rules = report["fail"]["report"]["rules"].as_array().unwrap();
    let mut fail_lines: Vec<_> = fail_rules
        .iter()
        .map(|finding| {
            (
                finding["file"].as_str().unwrap(),
                finding["line"].as_u64().unwrap(),
                finding["target"].as_str().unwrap(),
            )
        })
        .collect();
    fail_lines.sort_unstable();
    assert_eq!(
        fail_lines,
        vec![
            ("src/helper.ts", 5, "annotation-claims-lock"),
            ("src/query.ts", 5, "annotation-claims-lock"),
            ("src/query.ts", 6, "annotation-claims-lock"),
            ("src/query.ts", 16, "annotation-claims-lock"),
            ("src/query.ts", 27, "annotation-claims-lock"),
            ("src/query.ts", 33, "annotation-claims-lock"),
            ("src/query.ts", 38, "annotation-claims-lock"),
            ("src/query.ts", 44, "annotation-claims-lock"),
            ("src/query.ts", 69, "annotation-claims-lock"),
            ("src/query.ts", 73, "annotation-claims-lock"),
            ("src/query.ts", 74, "annotation-claims-lock"),
            ("src/query.ts", 79, "annotation-claims-lock"),
            ("src/query.ts", 98, "annotation-claims-lock"),
        ]
    );
    assert_eq!(report["advise"]["exitCode"], 0);
    let mut advise_lines: Vec<_> = report["advise"]["report"]["advisories"]
        .as_array()
        .unwrap()
        .iter()
        .map(|finding| {
            (
                finding["file"].as_str().unwrap(),
                finding["line"].as_u64().unwrap(),
                finding["target"].as_str().unwrap(),
            )
        })
        .collect();
    advise_lines.sort_unstable();
    assert_eq!(advise_lines, fail_lines);
}

#[test]
fn postgres_lock_written_rows_configured_marker_guard_snapshot() {
    let root = rules_path(RULE, "fixture", "configured-marker-guard");
    let report = assert_saved_fixture_report(
        "postgres_lock_written_rows_configured_marker_guard",
        &[("configured", root.clone(), root.join(".no-mistakes.yml"))],
        &[],
        &[],
    );
    let findings = report["configured"]["report"]["rules"].as_array().unwrap();
    assert_eq!(findings.len(), 1, "{findings:?}");
    assert_eq!(findings[0]["file"], "src/unmarked.ts");
    assert_eq!(findings[0]["target"], "guard-exists-lock");
}

#[test]
fn postgres_lock_written_rows_documented_guard_rust_snapshot() {
    let root = rules_path(RULE, "fixture", "documented-guard-rust");
    let report = assert_saved_fixture_report(
        "postgres_lock_written_rows_documented_guard_rust",
        &[("documented", root.clone(), root.join(".no-mistakes.yml"))],
        &[],
        &[],
    );
    let findings = report["documented"]["report"]["rules"].as_array().unwrap();
    assert_eq!(findings.len(), 2, "{findings:?}");
    let mut lines: Vec<_> = findings
        .iter()
        .map(|finding| finding["line"].as_u64().unwrap())
        .collect();
    lines.sort_unstable();
    assert_eq!(lines, [10, 18], "{findings:?}");
    assert!(findings
        .iter()
        .all(|finding| finding["target"] == "guard-exists-lock"));
}

#[test]
fn postgres_lock_written_rows_documented_guard_snapshot() {
    let root = rules_path(RULE, "fixture", "documented-guard");
    let report = assert_saved_fixture_report(
        "postgres_lock_written_rows_documented_guard",
        &[("documented", root.clone(), root.join(".no-mistakes.yml"))],
        &[],
        &[],
    );
    let findings = report["documented"]["report"]["rules"].as_array().unwrap();
    let mut lines: Vec<_> = findings
        .iter()
        .map(|finding| finding["line"].as_u64().unwrap())
        .collect();
    lines.sort_unstable();
    assert_eq!(lines, [5, 30, 40, 47, 65], "{findings:?}");
    assert!(findings
        .iter()
        .all(|finding| finding["target"] == "guard-exists-lock"));
}
