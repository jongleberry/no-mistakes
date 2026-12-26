use super::check_json_snapshot::{assert_saved_fixture_report, rules_path};

#[test]
fn postgres_index_evidence_check_json_snapshot() {
    let rule = "postgres-index-evidence";
    let report = assert_saved_fixture_report(
        "postgres_index_evidence",
        &[
            ("configured", "config.yml"),
            ("coverage", "coverage.yml"),
            ("default_joins", "default-joins.yml"),
            ("low", "low.yml"),
            ("proof_unterminated", "proof-unterminated.yml"),
            ("proof_wrong_constraint", "proof-wrong-constraint.yml"),
            ("proof_unenforced", "proof-unenforced.yml"),
            ("unknown_target", "unknown-target.yml"),
            ("unindexed_parent", "unindexed-parent.yml"),
            ("duplicate_target", "duplicate-target.yml"),
        ]
        .map(|(label, config)| {
            (
                label,
                rules_path(rule, "fixture", "."),
                rules_path(rule, "fixture", config),
            )
        }),
        &[],
        &[],
    );
    assert_eq!(report["configured"]["exitCode"], 1);
    assert_eq!(report["coverage"]["exitCode"], 1);
    let coverage_rules = report["coverage"]["report"]["rules"].as_array().unwrap();
    assert_eq!(coverage_rules.len(), 7);
    for (file, lines) in [
        ("coverage-writes.sql", &[3, 4, 5][..]),
        ("coverage-joins.sql", &[4, 5, 6, 7][..]),
    ] {
        for line in lines {
            assert!(coverage_rules
                .iter()
                .any(|finding| finding["file"] == file && finding["line"] == *line));
        }
    }
    assert_eq!(report["default_joins"]["exitCode"], 0);
    assert_eq!(report["low"]["exitCode"], 1);
    let low = &report["low"]["report"];
    let low_rules = low["rules"].as_array().unwrap();
    assert_eq!(low_rules.len(), 2);
    assert!(low_rules.iter().any(|finding| finding["line"] == 3));
    assert!(low_rules.iter().any(|finding| finding["line"] == 8));
    assert_eq!(low["advisories"].as_array().unwrap().len(), 3);
    for case in [
        "unknown_target",
        "unindexed_parent",
        "duplicate_target",
        "proof_unterminated",
        "proof_wrong_constraint",
        "proof_unenforced",
    ] {
        assert_eq!(report[case]["exitCode"], 1, "{case}");
        assert_eq!(
            report[case]["report"]["incomplete"][0]["consumer"], "postgres-bounded-statements",
            "{case}"
        );
    }
    let findings = report["configured"]["report"]["rules"].as_array().unwrap();
    for (file, expected) in [
        ("writes.sql", &[3, 4, 5, 6, 7][..]),
        ("joins.sql", &[1, 2, 7, 8, 9, 11, 12, 13, 15][..]),
    ] {
        let mut lines: Vec<_> = findings
            .iter()
            .filter(|finding| finding["file"] == file)
            .map(|finding| finding["line"].as_u64().unwrap())
            .collect();
        lines.sort_unstable();
        assert_eq!(lines, expected, "{file}");
    }
}
