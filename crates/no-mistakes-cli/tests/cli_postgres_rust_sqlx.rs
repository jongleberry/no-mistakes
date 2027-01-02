use super::check_json_snapshot::{assert_saved_fixture_report, rules_path};

#[test]
fn postgres_rust_sqlx_check_json_snapshot() {
    let root = rules_path("postgres-no-offset", "fixture", "rust-sqlx");
    let report = assert_saved_fixture_report(
        "postgres_rust_sqlx",
        &[("rust_sqlx", root.clone(), root.join(".no-mistakes.yml"))],
        &[],
        &[],
    );
    let findings = report["rust_sqlx"]["report"]["rules"].as_array().unwrap();
    let mut locations = findings
        .iter()
        .map(|finding| {
            (
                finding["rule"].as_str().unwrap(),
                finding["file"].as_str().unwrap(),
                finding["line"].as_u64().unwrap(),
            )
        })
        .collect::<Vec<_>>();
    locations.sort_unstable_by_key(|(_, _, line)| *line);
    assert_eq!(
        locations,
        [
            ("postgres-explicit-columns", "src/queries.rs", 3),
            ("postgres-bounded-statements", "src/queries.rs", 4),
            ("postgres-no-offset", "src/queries.rs", 5),
            (
                "postgres-no-transformed-uuid-predicates",
                "src/queries.rs",
                14
            ),
            ("postgres-no-offset", "src/queries.rs", 19),
        ]
    );
    let advisories = report["rust_sqlx"]["report"]["advisories"]
        .as_array()
        .unwrap();
    let incomplete = report["rust_sqlx"]["report"]["incomplete"]
        .as_array()
        .unwrap();
    assert!(incomplete.iter().any(|entry| {
        entry["consumer"] == "postgres-no-offset" && entry["file"] == "src/invalid.rs"
    }));
    assert_eq!(advisories.len(), 1);
    assert_eq!(advisories[0]["rule"], "postgres-no-offset");
    assert_eq!(advisories[0]["line"], 10);
}

#[test]
fn filesystem_rules_surface_selected_rust_parse_errors() {
    let root = rules_path("postgres-no-offset", "fixture", "rust-sqlx");
    let invalid = root.join("src/invalid.rs");
    let error = no_mistakes::codebase::rules::run_filesystem_rules_with_files(
        &root,
        Some(&root.join(".no-mistakes.yml")),
        std::slice::from_ref(&invalid),
    )
    .unwrap_err();
    let diagnostic = error
        .downcast_ref::<no_mistakes::codebase::check_outcome::CheckInputFailure>()
        .unwrap();
    assert!(diagnostic
        .file
        .as_ref()
        .unwrap()
        .ends_with("src/invalid.rs"));
    assert!(diagnostic.message.contains("could not analyze Rust SQL"));
}

#[test]
fn rust_sqlx_parentheses_and_multiline_literals_keep_the_sql_line() {
    let root = rules_path("postgres-no-offset", "fixture", "rust-sqlx-call-shapes");
    let findings = no_mistakes::codebase::rules::run_filesystem_rules_with_files(
        &root,
        Some(&root.join(".no-mistakes.yml")),
        &[root.join("src/queries.rs")],
    )
    .unwrap();
    let mut sites = findings
        .iter()
        .map(|finding| {
            assert_eq!(finding.file, "src/queries.rs");
            (finding.line, finding.target.as_deref())
        })
        .collect::<Vec<_>>();
    sites.sort_unstable();
    assert_eq!(sites, [(3, Some("offset")), (7, Some("offset#2"))]);
}

#[test]
fn postgres_rust_sqlx_parse_errors_reach_only_rust_consumers() {
    let root = rules_path("postgres-no-offset", "fixture", "rust-sqlx-parse-consumers");
    let report = assert_saved_fixture_report(
        "postgres_rust_sqlx_parse_consumers",
        &[("consumers", root.clone(), root.join(".no-mistakes.yml"))],
        &[],
        &[],
    );
    let report = &report["consumers"]["report"];
    let incomplete = report["incomplete"].as_array().unwrap();
    assert_eq!(incomplete.len(), 3, "{incomplete:?}");
    assert_eq!(incomplete[0]["consumer"], "postgres-bounded-statements");
    assert_eq!(incomplete[0]["file"], "src/invalid.rs");
    for entry in &incomplete[1..] {
        assert_eq!(entry["consumer"], "postgres-sql-statement-policy");
    }
    assert_eq!(incomplete[1]["file"], "src/invalid.rs");
    assert_eq!(incomplete[2]["file"], "src/statement-policy-only.rs");
    assert!(report["rules"].as_array().unwrap().iter().any(|finding| {
        finding["rule"] == "postgres-sql-statement-policy" && finding["file"] == "src/statement.ts"
    }));
}

#[test]
fn postgres_rust_sqlx_macros_and_aliases_check_json_snapshot() {
    let root = rules_path("postgres-no-offset", "fixture", "rust-sqlx-macros");
    let report = assert_saved_fixture_report(
        "postgres_rust_sqlx_macros_and_aliases",
        &[("macros", root.clone(), root.join(".no-mistakes.yml"))],
        &[],
        &[],
    );
    let report = &report["macros"]["report"];
    let mut sites = report["rules"]
        .as_array()
        .unwrap()
        .iter()
        .map(|finding| {
            (
                finding["file"].as_str().unwrap(),
                finding["line"].as_u64().unwrap(),
            )
        })
        .collect::<Vec<_>>();
    sites.sort_unstable();
    assert_eq!(
        sites,
        [
            ("src/concat.rs", 4),
            ("src/generic-shadow.rs", 8),
            ("src/glob.rs", 5),
            ("src/queries.rs", 6),
            ("src/queries.rs", 7),
            ("src/queries.rs", 8),
            ("src/queries.rs", 12),
            ("src/scopes.rs", 7),
            ("src/scopes.rs", 12),
            ("src/self-import.rs", 5),
            ("src/self-import.rs", 6),
            ("src/self-import.rs", 7),
            ("src/self-import.rs", 18),
            ("src/self-import.rs", 19),
            ("src/shadow.rs", 8),
            ("src/simple-import.rs", 5),
        ]
    );
    let advisories = report["advisories"].as_array().unwrap();
    assert_eq!(advisories.len(), 2);
    assert!(advisories
        .iter()
        .any(|entry| entry["file"] == "src/concat.rs" && entry["line"] == 6));
    assert!(advisories
        .iter()
        .any(|entry| entry["file"] == "src/queries.rs" && entry["line"] == 14));
}

#[test]
fn postgres_rust_sqlx_incomplete_macro_arguments_stay_unresolved() {
    let root = rules_path("postgres-no-offset", "fixture", "rust-sqlx-macro-errors");
    let report = assert_saved_fixture_report(
        "postgres_rust_sqlx_macro_errors",
        &[("macros", root.clone(), root.join(".no-mistakes.yml"))],
        &[],
        &[],
    );
    let report = &report["macros"]["report"];
    let findings = report["rules"].as_array().unwrap();
    let mut finding_lines: Vec<_> = findings
        .iter()
        .map(|item| item["line"].as_u64().unwrap())
        .collect();
    finding_lines.sort_unstable();
    assert_eq!(finding_lines, [7, 41]);
    let mut lines: Vec<_> = report["advisories"]
        .as_array()
        .unwrap()
        .iter()
        .map(|item| item["line"].as_u64().unwrap())
        .collect();
    lines.sort_unstable();
    assert_eq!(lines, [2, 3, 4, 5, 6, 27, 28, 29]);
}

#[test]
fn postgres_rust_sqlx_transactions_prove_only_awaited_executors() {
    let root = rules_path(
        "postgres-lock-written-rows-only",
        "fixture",
        "rust-sqlx-transactions",
    );
    let report = assert_saved_fixture_report(
        "postgres_rust_sqlx_transactions",
        &[("transactions", root.clone(), root.join(".no-mistakes.yml"))],
        &[],
        &[],
    );
    let report = &report["transactions"]["report"];
    let text = report.to_string();
    assert!(!text.contains("driver.py"), "{text}");
    assert!(!text.contains("shadow_rows"), "{text}");
    assert!(!text.contains("load_item"), "{text}");
    assert!(!text.contains("borrowed_lock"), "{text}");
    assert!(!text.contains("read_item"), "{text}");
    assert!(!text.contains("autocommit"), "{text}");
    assert!(text.contains("is not written"));
    assert!(text.contains("row key identity is unresolved"));
    assert!(text.contains("transaction membership is unresolved"));
    assert!(text.contains("must start with a /* name */ annotation"));
    let pair = [
        "postgres-lock-written-rows-only",
        "postgres-require-query-annotation",
    ];
    let rows = report["rules"].as_array().unwrap();
    assert!(rows
        .iter()
        .any(|r| r["line"] == 87 && r["affectedRules"] == serde_json::json!(pair)));
}

#[test]
fn postgres_rust_sqlx_followups_check_json_snapshot() {
    let root = rules_path(
        "postgres-lock-written-rows-only",
        "fixture",
        "rust-sqlx-followups",
    );
    let report = assert_saved_fixture_report(
        "postgres_rust_sqlx_followups",
        &[("executions", root.clone(), root.join(".no-mistakes.yml"))],
        &[],
        &[],
    );
    let report = &report["executions"]["report"];
    assert!(!report.to_string().contains("lock_unchanged"));
}

#[test]
fn postgres_rust_sqlx_loop_flow_check_json_snapshot() {
    let root = rules_path(
        "postgres-lock-written-rows-only",
        "fixture",
        "rust-sqlx-loop-flow",
    );
    assert_saved_fixture_report(
        "postgres_rust_sqlx_loop_flow",
        &[("executions", root.clone(), root.join(".no-mistakes.yml"))],
        &[],
        &[],
    );
}

#[test]
fn postgres_rust_sqlx_policies_check_json_snapshot() {
    let root = rules_path(
        "postgres-sql-statement-policy",
        "fixture",
        "rust-sqlx-policies",
    );
    let report = assert_saved_fixture_report(
        "postgres_rust_sqlx_policies",
        &[("policies", root.clone(), root.join(".no-mistakes.yml"))],
        &[],
        &[],
    );
    let rules = report["policies"]["report"]["rules"].as_array().unwrap();
    assert_eq!(rules.len(), 2);
    for (rule, line) in [
        ("postgres-sql-statement-policy", 2),
        ("postgres-required-predicates", 3),
    ] {
        assert!(rules.iter().any(|f| f["rule"] == rule && f["line"] == line));
    }
}

#[test]
fn postgres_rust_sqlx_consumers_check_json_snapshot() {
    let root = rules_path(
        "postgres-sql-shape-policy",
        "fixture",
        "rust-sqlx-consumers",
    );
    let report = assert_saved_fixture_report(
        "postgres_rust_sqlx_consumers",
        &[("consumers", root.clone(), root.join(".no-mistakes.yml"))],
        &[],
        &[],
    );
    let result = &report["consumers"]["report"];
    assert_eq!(result["rules"].as_array().unwrap().len(), 5);
    assert!(result["advisories"]
        .as_array()
        .unwrap()
        .iter()
        .any(|item| { item["rule"] == "postgres-grouping-not-aggregation" && item["line"] == 3 }));
}

#[test]
fn postgres_rust_sqlx_conflicts_check_json_snapshot() {
    let root = rules_path("postgres-conflict-ordering", "fixture", "rust-sqlx");
    let report = assert_saved_fixture_report(
        "postgres_rust_sqlx_conflicts",
        &[
            ("conflicts", root.clone(), root.join(".no-mistakes.yml")),
            ("isolated", root.clone(), root.join("conflict.yml")),
            ("low", root.clone(), root.join("low.yml")),
        ],
        &[],
        &[],
    );
    assert_eq!(report["low"]["report"]["rules"], serde_json::json!([]));
    assert_eq!(report["low"]["report"]["advisories"], serde_json::json!([]));
    let result = &report["conflicts"]["report"];
    let isolated = report["isolated"]["report"]["rules"].as_array().unwrap();
    assert_eq!(isolated.len(), 3);
    let rows = result["rules"].as_array().unwrap();
    for item in isolated.iter().filter(|row| row["line"] != 8) {
        assert!(rows.contains(item));
    }
    assert!(isolated.iter().any(|item| item["line"] == 8));
    assert_eq!(rows.len(), 7);
    assert!(rows.iter().any(|item| item["line"] == 8
        && item["affectedRules"]
            == serde_json::json!([
                "postgres-conflict-ordering",
                "postgres-idempotent-insert",
                "postgres-no-generated-column-writes"
            ])));
    assert!(rows.iter().any(|item| {
        item["rule"] == "postgres-no-generated-column-writes"
            && item["file"] == "src/input.rs"
            && item["line"] == 4
            && item["target"] == "unanalyzable"
    }));
    assert_eq!(result["advisories"].as_array().unwrap().len(), 2);
    assert_eq!(result["incomplete"].as_array().unwrap().len(), 4);
}

#[test]
fn postgres_rust_sqlx_provenance_check_json_snapshot() {
    let root = rules_path(
        "postgres-no-generated-column-writes",
        "fixture",
        "rust-sqlx-provenance",
    );
    let report = assert_saved_fixture_report(
        "postgres_rust_sqlx_provenance",
        &[
            ("max", root.clone(), root.join(".no-mistakes.yml")),
            ("low", root.clone(), root.join("low.yml")),
        ],
        &[],
        &[],
    );
    assert_eq!(report["low"]["report"]["rules"], serde_json::json!([]));
    assert_eq!(report["low"]["report"]["advisories"], serde_json::json!([]));
    assert!(report["low"]["report"]["incomplete"].is_null());
    let max = &report["max"]["report"];
    let rules = max["rules"].as_array().unwrap();
    assert_eq!(
        rules
            .iter()
            .map(|f| (
                f["rule"].as_str().unwrap(),
                f["file"].as_str().unwrap(),
                f["line"].as_u64().unwrap(),
                f["target"].as_str().unwrap(),
            ))
            .collect::<Vec<_>>(),
        [
            (
                "postgres-no-generated-column-writes",
                "src/queries.rs",
                2,
                "created_at",
            ),
            (
                "postgres-no-generated-column-writes",
                "src/queries.rs",
                4,
                "computed_at",
            ),
            (
                "postgres-no-generated-column-writes",
                "src/queries.rs",
                3,
                "unanalyzable",
            ),
            (
                "postgres-no-generated-column-writes",
                "src/queries.rs",
                8,
                "unanalyzable",
            ),
        ]
    );
    let advisories = max["advisories"].as_array().unwrap();
    assert_eq!(
        advisories
            .iter()
            .map(|f| (
                f["rule"].as_str().unwrap(),
                f["file"].as_str().unwrap(),
                f["line"].as_u64().unwrap(),
                f["target"].as_str().unwrap(),
            ))
            .collect::<Vec<_>>(),
        [
            (
                "postgres-json-relation-ids",
                "src/queries.rs",
                13,
                "column:orders.details",
            ),
            (
                "postgres-json-relation-ids",
                "src/queries.rs",
                15,
                "column:missing.orders.details",
            ),
            (
                "postgres-json-relation-ids",
                "src/queries.rs",
                16,
                "table:missing.orders",
            ),
            (
                "postgres-json-relation-ids",
                "src/queries.rs",
                18,
                "column:missing.orders.extra",
            ),
        ]
    );
    assert_eq!(max["incomplete"].as_array().unwrap().len(), 2);
}

#[test]
fn postgres_rust_sqlx_annotation_execution_parity_check_json_snapshot() {
    let root = rules_path(
        "postgres-require-query-annotation",
        "fixture",
        "rust-sqlx-execution-parity",
    );
    let report = assert_saved_fixture_report(
        "postgres_rust_sqlx_annotation_execution_parity",
        &[("annotation", root.clone(), root.join(".no-mistakes.yml"))],
        &[],
        &[],
    );
    let mut lines: Vec<_> = report["annotation"]["report"]["rules"]
        .as_array()
        .unwrap()
        .iter()
        .map(|finding| finding["line"].as_u64().unwrap())
        .collect();
    lines.sort_unstable();
    assert_eq!(lines, [9, 29, 39]);
}

#[test]
fn postgres_rust_sqlx_mappers_and_local_literals() {
    let root = rules_path("postgres-no-offset", "fixture", "rust-sqlx-mappers");
    let saved = assert_saved_fixture_report(
        "postgres_rust_sqlx_mappers",
        &[("mappers", root.clone(), root.join(".no-mistakes.yml"))],
        &[],
        &[],
    );
    let rows = saved["mappers"]["report"]["rules"].as_array().unwrap();
    let count = |file: &str, rule: &str| {
        rows.iter()
            .filter(|row| row["file"] == file && row["rule"] == rule)
            .count()
    };
    assert_eq!(count("read.rs", "postgres-require-query-annotation"), 4);
    assert_eq!(count("read.rs", "postgres-no-offset"), 4);
    assert_eq!(count("controls.rs", "postgres-no-offset"), 10);
    for row in rows {
        assert_ne!(row["file"], "001.sql");
        if row["rule"] == "postgres-no-offset" {
            assert_eq!(
                row["target"] == "unanalyzable" || row["queryCause"] == "opaque-sql-tail",
                row["file"] == "controls.rs"
            );
        }
    }
}
