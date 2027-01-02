use super::check_json_snapshot::{assert_saved_fixture, assert_saved_fixture_report, rules_path};

use std::path::PathBuf;

#[test]
fn postgres_executor_reexports_check_json_snapshot() {
    let root = no_mistakes::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../fixtures/postgres/executor-reexports"),
    );
    assert_saved_fixture(
        "postgres_executor_reexports",
        &["checks", "low", "max", "offset"]
            .map(|name| (name, root.clone(), root.join(format!("{name}.yml")))),
    );
}

#[test]
fn postgres_executor_recall_check_json_snapshot() {
    let registry = "postgres-no-mutable-sql-registry";
    let lock = "postgres-lock-ordering";
    assert_saved_fixture(
        "postgres_executor_recall",
        &[
            (
                "registry_writer_alias_sink_direct",
                rules_path(registry, "fixture", "fail-reexport-writer-only"),
                rules_path(registry, "configs", "registry.yml"),
            ),
            (
                "registry_reexport_both_routes",
                rules_path(registry, "fixture", "fail-reexport-alias"),
                rules_path(registry, "configs", "registry.yml"),
            ),
            (
                "registry_named_writer_namespace_sink",
                rules_path(registry, "fixture", "alias-named-writer-namespace-sink"),
                rules_path(registry, "configs", "registry.yml"),
            ),
            (
                "registry_namespace_writer_named_sink",
                rules_path(registry, "fixture", "alias-namespace-writer-named-sink"),
                rules_path(registry, "configs", "registry.yml"),
            ),
            (
                "registry_require_writer_named_sink",
                rules_path(registry, "fixture", "alias-require-writer-named-sink"),
                rules_path(registry, "configs", "registry.yml"),
            ),
            (
                "registry_named_writer_require_sink",
                rules_path(registry, "fixture", "alias-named-writer-require-sink"),
                rules_path(registry, "configs", "registry.yml"),
            ),
            (
                "malformed_dollar_token_stays_visible",
                rules_path(lock, "fixture", "fail-invalid-dollar-token"),
                rules_path(lock, "configs", "default.yml"),
            ),
            (
                "unclosed_sql_comment_preserves_exemption",
                rules_path(lock, "fixture", "pass-unclosed-sql-comment"),
                rules_path(lock, "configs", "default.yml"),
            ),
            (
                "lock_whitespace_and_comments",
                rules_path(lock, "fixture", "fail-lock-trivia"),
                rules_path(lock, "configs", "default.yml"),
            ),
            (
                "source_string_marker_still_fails",
                rules_path(lock, "fixture", "fail-source-string-marker"),
                rules_path(lock, "configs", "default.yml"),
            ),
            (
                "sql_string_marker_still_fails",
                rules_path(lock, "fixture", "fail-sql-string-marker"),
                rules_path(lock, "configs", "default.yml"),
            ),
            (
                "long_source_string_marker_still_fails",
                rules_path(lock, "fixture", "fail-long-source-string"),
                rules_path(lock, "configs", "default.yml"),
            ),
            (
                "dollar_sql_string_marker_still_fails",
                rules_path(lock, "fixture", "fail-dollar-sql-string"),
                rules_path(lock, "configs", "default.yml"),
            ),
            (
                "tagged_dollar_sql_string_marker_still_fails",
                rules_path(lock, "fixture", "fail-tagged-dollar-sql-string"),
                rules_path(lock, "configs", "default.yml"),
            ),
            (
                "unicode_dollar_sql_string_marker_still_fails",
                rules_path(lock, "fixture", "fail-unicode-dollar-sql-string"),
                rules_path(lock, "configs", "default.yml"),
            ),
            (
                "ordinary_backslash_sql_string_marker_still_fails",
                rules_path(lock, "fixture", "fail-ordinary-backslash-sql-string"),
                rules_path(lock, "configs", "default.yml"),
            ),
            (
                "escape_string_marker_still_fails",
                rules_path(lock, "fixture", "fail-escape-string-marker"),
                rules_path(lock, "configs", "default.yml"),
            ),
            (
                "backslash_adjacent_comment_marker_exempts",
                rules_path(lock, "fixture", "pass-backslash-adjacent-comment"),
                rules_path(lock, "configs", "default.yml"),
            ),
            (
                "long_source_comment_marker_exempts",
                rules_path(lock, "fixture", "pass-long-source-comment"),
                rules_path(lock, "configs", "default.yml"),
            ),
            (
                "dollar_adjacent_comment_marker_exempts",
                rules_path(lock, "fixture", "pass-dollar-adjacent-comment"),
                rules_path(lock, "configs", "default.yml"),
            ),
            (
                "nested_sql_comment_marker_exempts",
                rules_path(lock, "fixture", "pass-nested-sql-comment"),
                rules_path(lock, "configs", "default.yml"),
            ),
            (
                "source_comment_marker_exempts",
                rules_path(lock, "fixture", "pass-source-comment-marker"),
                rules_path(lock, "configs", "default.yml"),
            ),
            (
                "sql_comment_marker_exempts",
                rules_path(lock, "fixture", "pass-sql-comment-marker"),
                rules_path(lock, "configs", "default.yml"),
            ),
        ],
    );
}

#[test]
fn silent_executors_check_json_snapshot() {
    let rule = "postgres-no-offset";
    let reports = assert_saved_fixture_report(
        "postgres_silent_executors",
        &[(
            "choices",
            rules_path(rule, "fixture", "silent-executors"),
            rules_path(rule, "configs", "silent-executors.yml"),
        )],
        &[],
        &["--only", rule, "--effort", "max"],
    );
    let report = &reports["choices"]["report"];
    let findings = report["rules"].as_array().unwrap();
    let gaps = report["unprovenMemberQuerySites"].as_array().unwrap();
    for (file, lines) in [
        ("full.ts", &[17][..]),
        ("borrowed.ts", &[16]),
        (
            "variants.ts",
            &[5, 11, 17, 22, 23, 30, 31, 32, 38, 39, 46, 47, 48],
        ),
    ] {
        for &line in lines {
            let matches = |site: &serde_json::Value| site["file"] == file && site["line"] == line;
            let analyzed = findings
                .iter()
                .any(|site| matches(site) && site["rule"] == rule);
            let unproven = gaps.iter().any(|site| {
                matches(site)
                    && site["reason"]
                        .as_str()
                        .is_some_and(|reason| !reason.is_empty())
            });
            let expected_gap = file == "variants.ts" && matches!(line, 38 | 39 | 46 | 47);
            assert_eq!(
                (analyzed, unproven),
                (!expected_gap, expected_gap),
                "{file}:{line}"
            );
        }
    }
}

#[test]
fn executor_property_choices_check_json_snapshot() {
    let rule = "postgres-no-offset";
    let reports = assert_saved_fixture_report(
        "postgres_executor_property_choices",
        &[(
            "choices",
            rules_path(rule, "fixture", "executor-property-choices"),
            rules_path(rule, "configs", "executor-property-choices.yml"),
        )],
        &[],
        &["--only", rule, "--effort", "max"],
    );
    let report = &reports["choices"]["report"];
    let findings = report["rules"].as_array().unwrap();
    let gaps = report["unprovenMemberQuerySites"].as_array().unwrap();
    let finding_at = |line: u32, target: &str| {
        findings.iter().any(|site| {
            site["file"] == "src/choices.mts"
                && site["line"] == line
                && site["target"].as_str().is_some_and(|found| found.starts_with(target))
        })
    };
    let gaps_at = |line: u32| {
        gaps.iter()
            .filter(|site| site["file"] == "src/choices.mts" && site["line"] == line)
            .count()
    };
    for line in [
        8, 13, 18, 24, 74, 81, 85, 89, 101, 108, 113, 118, 123, 127, 131, 136, 142, 147,
        151, 158, 168, 178, 183, 194, 199, 204, 209, 214, 220, 224,
    ] {
        assert!(finding_at(line, "offset"), "line {line} must analyze the literal OFFSET");
        assert_eq!(gaps_at(line), 0, "line {line} must not be a gap");
    }
    for line in [29, 35, 42, 69, 94] {
        assert!(finding_at(line, "unanalyzable"), "line {line} must keep the SQL dynamic");
        assert_eq!(gaps_at(line), 0, "line {line} must not be a gap");
    }
    for line in [48, 53, 58, 163, 237] {
        assert!(!finding_at(line, ""), "line {line} must not be analyzed");
        assert_eq!(gaps_at(line), 1, "line {line} must stay unproven");
    }
    assert!(!finding_at(63, ""), "destructured unknown executors must not be analyzed");
    for line in [232, 242] {
        assert!(!finding_at(line, ""), "ordinary helper properties must not be query sites");
        assert_eq!(gaps_at(line), 0, "ordinary helper properties must not be a gap");
    }
}

#[test]
fn silent_executors_review_check_json_snapshot() {
    let rule = "postgres-no-offset";
    assert_saved_fixture_report(
        "postgres_silent_executors_review",
        &[(
            "review",
            rules_path(rule, "fixture", "silent-executors-review"),
            rules_path(rule, "configs", "silent-executors.yml"),
        )],
        &[],
        &["--only", rule, "--effort", "max"],
    );
}

#[test]
fn borrowed_owned_check_json_snapshot() {
    let rule = "postgres-no-offset";
    let reports = assert_saved_fixture_report(
        "postgres_borrowed_owned",
        &[(
            "choices",
            rules_path(rule, "fixture", "borrowed-owned"),
            rules_path(rule, "configs", "borrowed-owned.yml"),
        )],
        &[],
        &["--effort", "max"],
    );
    let report = &reports["choices"]["report"];
    let findings = report["rules"].as_array().unwrap();
    for file in ["borrowed.ts", "owned.ts", "join.ts", "full.ts"] {
        let offsets: Vec<_> = findings
            .iter()
            .filter(|row| row["file"] == file && row["rule"] == rule && row["target"] == "offset")
            .collect();
        assert_eq!(offsets.len(), 2, "{file}");
        for pair in [
            "table = 'a_votes', entityColumn = 'a_id'",
            "table = 'b_votes', entityColumn = 'b_id'",
        ] {
            assert!(
                offsets
                    .iter()
                    .any(|row| row["message"].as_str().unwrap().contains(pair)),
                "{file}: {pair}"
            );
        }
    }
    assert_eq!(
        findings
            .iter()
            .filter(|row| row["file"] == "full.ts"
                && row["rule"] == "postgres-lock-inventory"
                && row["target"] == "for-update")
            .count(),
        2
    );
    assert_eq!(findings.len(), 10);
    let gaps = report["unprovenMemberQuerySites"].as_array().unwrap();
    assert_eq!(gaps.len(), 1);
    assert_eq!(gaps[0]["file"], "untyped.ts");
    assert_eq!(gaps[0]["reason"], "unproven fallback left operand");
}

#[test]
fn reference_order_check_json_snapshot() {
    let reports = assert_saved_fixture_report(
        "postgres_reference_order",
        &[(
            "order",
            rules_path("postgres-no-offset", "fixture", "reference-order"),
            std::path::PathBuf::new(),
        )],
        &[],
        &["--effort", "max"],
    );
    let report = &reports["order"]["report"];
    let lines = |key: &str| {
        report[key]
            .as_array()
            .unwrap()
            .iter()
            .map(|site| site["line"].as_u64().unwrap())
            .collect::<Vec<_>>()
    };
    assert_eq!(lines("rules"), [16, 28, 36, 7]);
    assert_eq!(lines("unprovenMemberQuerySites"), [26, 45]);
}

#[test]
fn direct_member_order_check_json_snapshot() {
    let reports = assert_saved_fixture_report(
        "postgres_direct_member_order",
        &[(
            "order",
            rules_path("postgres-no-offset", "fixture", "direct-member-order"),
            std::path::PathBuf::new(),
        )],
        &[],
        &["--effort", "max"],
    );
    let rules = reports["order"]["report"]["rules"].as_array().unwrap();
    let mut sites = rules
        .iter()
        .map(|rule| {
            (
                rule["line"].as_u64().unwrap(),
                rule["target"].as_str().unwrap(),
            )
        })
        .collect::<Vec<_>>();
    sites.sort_unstable();
    assert_eq!(
        sites,
        [
            (4, "offset"),
            (10, "unanalyzable"),
            (16, "unanalyzable"),
            (23, "offset#2")
        ]
    );
}

#[test]
fn postgres_reexport_query_text_check_json_snapshot() {
    let root = no_mistakes::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../fixtures/postgres/reexport-query-text"),
    );
    for effort in ["low", "max"] {
        let reports = assert_saved_fixture_report(
            &format!("postgres_reexport_query_text_{effort}"),
            &[("queries", root.clone(), root.join("checks.yml"))],
            &[],
            &["--effort", effort],
        );
        let report = &reports["queries"]["report"];
        let advisories = report["advisories"].as_array().unwrap();
        assert_eq!(advisories.len(), 3);
        assert_eq!(advisories[0]["line"], 11);
        assert_eq!(advisories[0]["target"], "unanalyzable");
        let stars: Vec<_> = report["rules"]
            .as_array()
            .unwrap()
            .iter()
            .map(|finding| finding["line"].as_u64().unwrap())
            .collect();
        match effort {
            "low" => assert_eq!(stars, [7, 8]),
            _ => assert_eq!(stars, [4, 5, 7, 8]),
        }
        for (finding, line) in advisories[1..].iter().zip([4, 5]) {
            assert_eq!(finding["line"], line);
            assert_eq!(finding["target"], "column:orders.details");
        }
    }
}

#[test]
fn postgres_explain_reexported_objects_check_json_snapshot() {
    let root = no_mistakes::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../fixtures/postgres/reexport-query-text"),
    );
    let reports = assert_saved_fixture_report(
        "postgres_explain_reexported_objects",
        &[("explain", root.clone(), root.join("explain.yml"))],
        &[],
        &[],
    );
    let findings = reports["explain"]["report"]["rules"].as_array().unwrap();
    assert_eq!(findings.len(), 2);
    for (finding, line) in findings.iter().zip([3, 4]) {
        assert_eq!(finding["line"], line);
        assert_eq!(finding["target"], "UPDATE");
    }
}

#[test]
fn postgres_deferred_rollback_check_json_snapshot() {
    let root = no_mistakes::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../fixtures/postgres/deferred-rollback"),
    );
    let reports = assert_saved_fixture_report(
        "postgres_deferred_rollback",
        &[("rollback", root.clone(), root.join("checks.yml"))],
        &[],
        &[],
    );
    let report = &reports["rollback"]["report"];
    assert!(report["advisories"].as_array().unwrap().is_empty());
    let findings = report["rules"].as_array().unwrap();
    assert_eq!(findings.len(), 3);
    for (file, line, reason) in [
        ("named.ts", 34, "transaction that commits"),
        ("named.ts", 42, "autocommit enabled"),
        ("store/src/relative.ts", 14, "autocommit enabled"),
    ] {
        assert!(findings.iter().any(|finding| finding["file"] == file
            && finding["line"] == line
            && finding["message"].as_str().unwrap().contains(reason)));
    }
}

#[test]
fn postgres_exported_array_rollback_check_json_snapshot() {
    let root = no_mistakes::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../fixtures/postgres/exported-array-rollback"),
    );
    let reports = assert_saved_fixture_report(
        "postgres_exported_array_rollback",
        &[("queries", root.clone(), root.join("checks.yml"))],
        &[],
        &[],
    );
    let report = &reports["queries"]["report"];
    for (category, target, lines) in [
        ("advisories", "unanalyzable", [7, 8]),
        ("rules", "DELETE", [10, 11]),
    ] {
        let findings = report[category].as_array().unwrap();
        assert_eq!(findings.len(), 2);
        for (finding, line) in findings.iter().zip(lines) {
            assert_eq!(finding["file"], "choice.ts");
            assert_eq!(finding["line"], line);
            assert_eq!(finding["target"], target);
        }
    }
}

#[test]
fn executor_choice_replacements_check_json_snapshot() {
    let rule = "postgres-no-offset";
    let reports = assert_saved_fixture_report(
        "postgres_choice_replacements",
        &[(
            "choices",
            rules_path(rule, "fixture", "choice-replacements"),
            rules_path(rule, "configs", "executor-property-choices.yml"),
        )],
        &[],
        &["--only", rule, "--effort", "max"],
    );
    let report = &reports["choices"]["report"];
    let lines = |field: &str| {
        let mut lines: Vec<_> = report[field]
            .as_array()
            .unwrap()
            .iter()
            .map(|site| site["line"].as_u64().unwrap())
            .collect();
        lines.sort_unstable();
        lines
    };
    assert_eq!(lines("rules"), [22]);
    assert_eq!(lines("unprovenMemberQuerySites"), [10, 16, 30, 31, 32, 33]);
}
