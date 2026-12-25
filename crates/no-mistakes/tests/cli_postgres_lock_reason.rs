use super::check_json_snapshot::{
    assert_saved_fixture_checked, assert_saved_fixture_report, rules_path,
};

#[test]
fn postgres_lock_reason_callback_semicolons_check_json_snapshot() {
    let fixtures = [
        ("callback-semicolons", &[14][..]),
        ("callback-reason-scope", &[4, 9][..]),
        ("concise-arrow-reasons", &[9, 14][..]),
        ("nested-arrow-declarations", &[6, 14, 18][..]),
        ("standalone-arrow-scope", &[4][..]),
        ("standalone-arrow-claims", &[14][..]),
        ("standalone-arrow-outside", &[5, 22, 23][..]),
    ];
    let cases = fixtures.map(|(name, _)| {
        let root = rules_path("postgres-lock-reason", "fixture", name);
        (name, root.clone(), root.join(".no-mistakes.yml"))
    });
    assert_saved_fixture_checked(
        "postgres_lock_reason_callback_semicolons",
        &cases,
        &[],
        false,
        &[],
        &mut |reports| {
            for (fixture, expected_lines) in fixtures {
                let result = &reports[fixture];
                assert_eq!(result["exitCode"], 1, "{fixture} {result}");
                let findings = result["report"]["rules"].as_array().unwrap();
                let mut lines = findings
                    .iter()
                    .map(|finding| {
                        assert_eq!(finding["file"], "locks.ts");
                        finding["line"].as_u64().unwrap()
                    })
                    .collect::<Vec<_>>();
                lines.sort_unstable();
                assert_eq!(lines, expected_lines, "{fixture} {findings:?}");
            }
        },
    );
}

#[test]
fn postgres_lock_reason_isolation_gaps_check_json_snapshot() {
    let root = rules_path("postgres-lock-reason", "fixture", "isolation-gaps");
    let cases = [
        (
            "isolation-gaps",
            root.clone(),
            root.join(".no-mistakes.yml"),
        ),
        (
            "baseline-report",
            root.clone(),
            root.join("baseline-report.yml"),
        ),
    ];
    assert_saved_fixture_checked(
        "postgres_lock_reason_isolation_gaps",
        &cases,
        &[],
        false,
        &[],
        &mut |reports| {
            assert!(
                reports["baseline-report"]["report"]["rules"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .any(|finding| {
                        finding["message"]
                            .as_str()
                            .unwrap()
                            .contains("transaction isolation for the UX lock is unknown")
                    }),
                "{}",
                reports["baseline-report"]
            );
            let report = &reports["isolation-gaps"]["report"];
            let locations = |category: &str| {
                report[category]
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(|finding| {
                        (
                            finding["file"].as_str().unwrap(),
                            finding["line"].as_u64().unwrap(),
                        )
                    })
                    .collect::<Vec<_>>()
            };
            assert_eq!(
                (locations("rules"), locations("advisories")),
                (
                    vec![
                        ("materialized.sql", 25),
                        ("materialized.sql", 32),
                        ("materialized.sql", 49),
                        ("materialized.sql", 57),
                    ],
                    vec![
                        ("routine.sql", 15),
                        ("routine.sql", 16),
                        ("routine.sql", 3),
                        ("routine.sql", 5),
                        // Replacing the transaction's own `query` (21 and 9) is a gap.
                        ("unproven.ts", 21),
                        ("unproven.ts", 7),
                        ("unproven.ts", 9),
                    ],
                )
            );
        },
    );
}

#[test]
fn postgres_lock_reason_check_json_snapshot() {
    let cases = [
        (
            "isolation",
            rules_path("postgres-lock-reason", "fixture", "isolation"),
            rules_path(
                "postgres-lock-reason",
                "fixture",
                "isolation/.no-mistakes.yml",
            ),
        ),
        (
            "ts-parser",
            rules_path("postgres-lock-reason", "fixture", "ts-parser"),
            rules_path(
                "postgres-lock-reason",
                "fixture",
                "ts-parser/.no-mistakes.yml",
            ),
        ),
        (
            "imported-effects",
            rules_path("postgres-lock-reason", "fixture", "review-imported-effects"),
            rules_path(
                "postgres-lock-reason",
                "fixture",
                "review-imported-effects/.no-mistakes.yml",
            ),
        ),
        (
            "option-routing",
            rules_path("postgres-lock-reason", "fixture", "option-routing"),
            rules_path(
                "postgres-lock-reason",
                "fixture",
                "option-routing/.no-mistakes.yml",
            ),
        ),
        (
            "pass",
            rules_path("postgres-lock-reason", "fixture", "pass"),
            rules_path("postgres-lock-reason", "fixture", "pass/.no-mistakes.yml"),
        ),
        (
            "advisory",
            rules_path("postgres-lock-reason", "fixture", "advisory"),
            rules_path(
                "postgres-lock-reason",
                "fixture",
                "advisory/.no-mistakes.yml",
            ),
        ),
        (
            "error",
            rules_path("postgres-lock-reason", "fixture", "error"),
            rules_path("postgres-lock-reason", "fixture", "error/.no-mistakes.yml"),
        ),
        (
            "unanalyzable-advise",
            rules_path("postgres-lock-reason", "fixture", "unanalyzable"),
            rules_path("postgres-lock-reason", "fixture", "unanalyzable/advise.yml"),
        ),
        (
            "unanalyzable-report",
            rules_path("postgres-lock-reason", "fixture", "unanalyzable"),
            rules_path("postgres-lock-reason", "fixture", "unanalyzable/report.yml"),
        ),
        (
            "unanalyzable-ignore",
            rules_path("postgres-lock-reason", "fixture", "unanalyzable"),
            rules_path("postgres-lock-reason", "fixture", "unanalyzable/ignore.yml"),
        ),
        (
            "suppressed",
            rules_path("postgres-lock-reason", "fixture", "suppressed"),
            rules_path(
                "postgres-lock-reason",
                "fixture",
                "suppressed/.no-mistakes.yml",
            ),
        ),
        (
            "local-origin",
            rules_path("postgres-lock-reason", "fixture", "local-origin"),
            rules_path(
                "postgres-lock-reason",
                "fixture",
                "local-origin/.no-mistakes.yml",
            ),
        ),
        (
            "co-demand",
            rules_path("postgres-lock-reason", "fixture", "co-demand"),
            rules_path(
                "postgres-lock-reason",
                "fixture",
                "co-demand/.no-mistakes.yml",
            ),
        ),
        (
            "co-demand-inventory-only",
            rules_path("postgres-lock-reason", "fixture", "co-demand"),
            rules_path(
                "postgres-lock-reason",
                "fixture",
                "co-demand/inventory-only.yml",
            ),
        ),
    ];
    let reports = assert_saved_fixture_report("postgres_lock_reason", &cases, &[], &[]);
    assert_eq!(reports["ts-parser"]["exitCode"], 1);
    assert_eq!(
        reports["ts-parser"]["report"]["rules"]
            .as_array()
            .unwrap()
            .len(),
        2
    );
    assert_eq!(reports["isolation"]["exitCode"], 1);
    assert_eq!(
        reports["isolation"]["report"]["rules"]
            .as_array()
            .unwrap()
            .len(),
        47
    );
    assert_eq!(
        reports["isolation"]["report"]["advisories"]
            .as_array()
            .unwrap()
            .len(),
        39
    );
    assert_eq!(reports["option-routing"]["report"]["rules"][0]["line"], 6);
    assert_eq!(
        reports["option-routing"]["report"]["advisories"][0]["line"],
        8
    );
    assert_eq!(reports["pass"]["exitCode"], 0);
    assert_eq!(reports["pass"]["report"]["rules"], serde_json::json!([]));
    assert_eq!(
        reports["pass"]["report"]["advisories"],
        serde_json::json!([])
    );

    assert_eq!(reports["advisory"]["exitCode"], 0);
    assert_eq!(
        reports["advisory"]["report"]["rules"],
        serde_json::json!([])
    );
    assert!(!reports["advisory"]["report"]["advisories"]
        .as_array()
        .unwrap()
        .is_empty());

    assert_eq!(reports["error"]["exitCode"], 1);
    assert_eq!(
        reports["error"]["report"]["rules"]
            .as_array()
            .unwrap()
            .len(),
        5
    );

    assert_eq!(reports["unanalyzable-advise"]["exitCode"], 0);
    assert_eq!(
        reports["unanalyzable-advise"]["report"]["advisories"]
            .as_array()
            .unwrap()
            .len(),
        3
    );
    assert_eq!(reports["unanalyzable-report"]["exitCode"], 1);
    assert_eq!(
        reports["unanalyzable-report"]["report"]["rules"]
            .as_array()
            .unwrap()
            .len(),
        3
    );
    assert_eq!(reports["unanalyzable-ignore"]["exitCode"], 0);
    assert_eq!(
        reports["unanalyzable-ignore"]["report"]["rules"],
        serde_json::json!([])
    );
    assert_eq!(
        reports["unanalyzable-ignore"]["report"]["advisories"],
        serde_json::json!([])
    );

    assert_eq!(reports["suppressed"]["exitCode"], 0);
    assert_eq!(
        reports["suppressed"]["report"]["rules"],
        serde_json::json!([])
    );
    assert_eq!(
        reports["suppressed"]["report"]["advisories"],
        serde_json::json!([])
    );

    assert_eq!(reports["local-origin"]["exitCode"], 0);
    assert_eq!(
        reports["local-origin"]["report"]["rules"],
        serde_json::json!([])
    );

    assert_eq!(
        reports["co-demand"]["report"]["rules"],
        reports["co-demand-inventory-only"]["report"]["rules"]
    );
    assert_eq!(
        reports["co-demand"]["report"]["advisories"]
            .as_array()
            .unwrap()
            .len(),
        2
    );
}

#[test]
fn postgres_lock_reason_rejects_invalid_options_at_config_load() {
    let root = rules_path("postgres-lock-reason", "fixture", "invalid-options");
    for (config, expected) in [
        ("empty-marker.yml", "non-empty and contain no whitespace"),
        (
            "whitespace-marker.yml",
            "non-empty and contain no whitespace",
        ),
        ("negative-max-unmarked.yml", "maxUnmarked"),
        ("unknown-key.yml", "unknown field `unknownKnob`"),
        ("empty-helper.yml", "helpers must be non-empty names"),
        ("invalid-unanalyzable.yml", "invalid options.unanalyzable"),
        ("invalid-glob.yml", "sqlInclude"),
    ] {
        let output = std::process::Command::new(env!("CARGO_BIN_EXE_no-mistakes"))
            .args(["--lock-timeout", "0", "check", "--root"])
            .arg(&root)
            .args(["--config", config, "--format", "json"])
            .output()
            .unwrap();
        assert_eq!(
            output.status.code(),
            Some(2),
            "{config}: stdout={} stderr={}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        );
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert!(stderr.contains(expected), "{config}: {stderr}");
    }
}

#[test]
fn postgres_lock_reason_ratchet_check_json_snapshot() {
    let root = rules_path("postgres-lock-reason", "fixture", "ratchet");
    let cases = [
        "over",
        "at",
        "under",
        "asterisk",
        "label",
        "unicode",
        "imported",
        "imported-locks",
        "imported-helpers",
        "imported-builder",
        "composed-import",
        "composed-import-fallback",
        "physical",
        "repeated-locks",
        "same-file-append",
        "distinct-fragment-offsets",
        "overlap",
        "marker-category",
        "marker-prevents",
        "marker-writer",
        "shifted",
    ]
    .map(|name| (name, root.clone(), root.join(format!("{name}.yml"))));
    let reports = assert_saved_fixture_report("postgres_lock_reason_ratchet", &cases, &[], &[]);
    assert_eq!(reports["over"]["exitCode"], 1);
    assert_eq!(reports["asterisk"]["exitCode"], 0);
    assert_eq!(reports["overlap"]["exitCode"], 0);
    assert_eq!(reports["marker-category"]["exitCode"], 1);
    let category = reports["marker-category"]["report"]["rules"]
        .as_array()
        .unwrap();
    assert_eq!(category.len(), 1);
    assert_eq!(category[0]["line"], 3);
    for case in ["marker-prevents", "marker-writer"] {
        assert_eq!(reports[case]["exitCode"], 1);
        let findings = reports[case]["report"]["rules"].as_array().unwrap();
        assert_eq!(findings.len(), 1);
        assert_eq!(findings[0]["line"], 3);
    }
    assert_eq!(reports["shifted"]["exitCode"], 1);
    let shifted = reports["shifted"]["report"]["rules"].as_array().unwrap();
    assert_eq!(shifted.len(), 3);
    assert!(shifted.iter().any(|finding| {
        finding["message"]
            .as_str()
            .unwrap()
            .contains("found 2 unmarked PostgreSQL lock sites")
    }));
    assert_eq!(reports["label"]["exitCode"], 0);
    assert_eq!(reports["unicode"]["exitCode"], 1);
    assert_eq!(reports["imported"]["exitCode"], 1);
    assert_eq!(reports["imported-locks"]["exitCode"], 1);
    assert_eq!(reports["imported-builder"]["exitCode"], 1);
    assert!(reports["imported-builder"]["report"]["rules"]
        .as_array()
        .unwrap()
        .iter()
        .any(|finding| finding["message"]
            .as_str()
            .unwrap()
            .contains("found 2 unmarked PostgreSQL lock sites")));
    for case in ["composed-import", "composed-import-fallback"] {
        assert_eq!(reports[case]["exitCode"], 1);
        assert!(reports[case]["report"]["rules"]
            .as_array()
            .unwrap()
            .iter()
            .any(|finding| finding["message"]
                .as_str()
                .unwrap()
                .contains("found 2 unmarked PostgreSQL lock sites")));
    }
    let imported_helpers = &reports["imported-helpers"];
    assert_eq!(imported_helpers["exitCode"], 1);
    assert_eq!(
        imported_helpers["report"]["rules"]
            .as_array()
            .unwrap()
            .len(),
        3
    );
    assert!(imported_helpers["report"]["rules"]
        .as_array()
        .unwrap()
        .iter()
        .any(|finding| finding["message"]
            .as_str()
            .unwrap()
            .contains("found 2 unmarked PostgreSQL lock sites")));
    assert_eq!(reports["physical"]["exitCode"], 0);
    assert_eq!(reports["repeated-locks"]["exitCode"], 0);
    assert_eq!(reports["same-file-append"]["exitCode"], 0);
    assert_eq!(
        reports["same-file-append"]["report"]["advisories"],
        serde_json::json!([])
    );
    let different = &reports["distinct-fragment-offsets"];
    assert_eq!(different["exitCode"], 1);
    assert!(different["report"]["rules"]
        .as_array()
        .unwrap()
        .iter()
        .any(|finding| {
            finding["message"]
                .as_str()
                .unwrap()
                .contains("found 2 unmarked PostgreSQL lock sites")
        }));
    assert_eq!(
        reports["repeated-locks"]["report"]["advisories"],
        serde_json::json!([])
    );
    assert_eq!(reports["at"]["exitCode"], 0);
    assert_eq!(reports["under"]["exitCode"], 0);
    assert_eq!(
        reports["under"]["report"]["advisories"]
            .as_array()
            .unwrap()
            .len(),
        1
    );
}
