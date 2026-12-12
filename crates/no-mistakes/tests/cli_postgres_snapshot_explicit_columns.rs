use super::check_json_snapshot::{assert_saved_fixture, rules_path};

#[test]
fn postgres_explicit_columns_view_width_verdict_snapshot() {
    let root = rules_path("postgres-explicit-columns", "fixture", "view-width-verdict");
    super::check_json_snapshot::assert_saved_fixture_with_env_and_args(
        "postgres_explicit_columns_view_width_verdict",
        &[("view", root.clone(), root.join(".no-mistakes.yml"))],
        &[],
        &["--include-sql-verdicts"],
    );
}

#[test]
fn postgres_explicit_columns_check_json_snapshot() {
    let rule = "postgres-explicit-columns";
    // Counts, messages, lines, targets, emptiness, and option effects from the
    // rule's check_with_files tests. Suppression cases with directives are the
    // CLI outcome; sibling fixtures drop the directive and keep the line.
    let cases = [
        ("reported", "reported", "relations.yml"),
        ("standalone_table", "standalone", "relations.yml"),
        ("table_set_arms", "arms", "relations.yml"),
        ("valid_examples", "pass", "relations.yml"),
        // Messages must not contain view_public_tags.
        ("max_columns_zero", "max-zero", "max-zero.yml"),
        ("joins_and_qualified", "wide", "relations.yml"),
        (
            "cte_alias_and_json_upper",
            "quiet-wrappers",
            "relations.yml",
        ),
        ("returning_disabled", "returning-only", "returning-off.yml"),
        (
            "whole_row_functions_cleared",
            "json-upper",
            "whole-row-off.yml",
        ),
        ("default_sql_include", "edges", "catalog-only.yml"),
        ("suppressed_stars", "suppress", "relations.yml"),
        ("unsuppressed_stars", "suppress-raw", "relations.yml"),
        // imported-source.mts:32 must be present.
        ("helper_literals", "helper-raw", "helper.yml"),
        // imported-source.mts:32 must be absent.
        (
            "helper_literals_suppressed",
            "helper-suppressed",
            "helper.yml",
        ),
        // Findings must not name src/imported-.
        ("helper_without_caller", "helper-no-caller", "helper.yml"),
        ("projection_lines", "lines", "deferred.yml"),
        ("qualified_targets", "qualified", "deferred.yml"),
        ("cte_names", "ctes", "deferred.yml"),
        (
            "qualified_relation_list",
            "qualified",
            "deferred-listed.yml",
        ),
        ("dml_cte_returning", "dml-ctes", "deferred.yml"),
        (
            "dml_cte_returning_disabled",
            "dml-ctes",
            "deferred-returning-off.yml",
        ),
        ("returning_peers", "peers", "deferred.yml"),
        (
            "whole_row_expressions",
            "functions",
            "deferred-whole-row-off.yml",
        ),
        ("whole_row_functions_allowed", "functions", "deferred.yml"),
        ("values_read", "values", "deferred.yml"),
        ("dynamic_and_parse_failures", "queries", "deferred-db.yml"),
        (
            "dynamic_failures_ignored",
            "queries",
            "deferred-db-ignore.yml",
        ),
        ("invalid_sql", "invalid", "deferred.yml"),
        ("invalid_sql_ignored", "invalid", "deferred-ignore.yml"),
        // Messages must not contain view_public_tags.
        ("known_view_unlisted", "view", "deferred-view-max.yml"),
        ("known_view_listed", "view", "deferred-view-listed.yml"),
        ("insert_aliases", "insert-alias", "deferred.yml"),
        ("function_lines", "function-lines-raw", "lenient-lines.yml"),
        (
            "function_lines_suppressed",
            "function-lines",
            "lenient-lines.yml",
        ),
        ("lenient_lines", "lenient-lines-raw", "lenient-lines.yml"),
        (
            "lenient_lines_suppressed",
            "lenient-lines",
            "lenient-lines.yml",
        ),
        (
            "lenient_returning_lines",
            "lenient-returning-raw",
            "lenient-returning.yml",
        ),
        (
            "lenient_returning_suppressed",
            "lenient-returning",
            "lenient-returning.yml",
        ),
        ("span_suppress_sql", "suppress-sql-raw", "deferred-db.yml"),
        (
            "span_suppress_sql_hidden",
            "suppress-sql",
            "deferred-db.yml",
        ),
        ("span_suppress_ts", "suppress-ts-raw", "deferred-db.yml"),
        ("span_suppress_ts_hidden", "suppress-ts", "deferred-db.yml"),
        (
            "fragment_checks_all",
            "fragment-checks",
            "fragment-checks-ignore.yml",
        ),
        (
            "fragment_checks_views_and_ctes",
            "fragment-checks",
            "fragment-checks-views-ctes.yml",
        ),
        (
            "fragment_checks_unresolved_advisories",
            "fragment-checks",
            "fragment-checks-unresolved.yml",
        ),
    ]
    .map(|(label, fixture, config)| {
        (
            label,
            rules_path(rule, "fixture", fixture),
            rules_path(rule, "configs", config),
        )
    });
    assert_saved_fixture("postgres_explicit_columns", &cases);
}

#[test]
fn postgres_explicit_columns_expression_fragments_check_json_snapshot() {
    let rule = "postgres-explicit-columns";
    assert_saved_fixture(
        "postgres_explicit_columns_expression_fragments",
        &[(
            "expression_fragments",
            rules_path(rule, "fixture", "fragment-expressions"),
            rules_path(rule, "configs", "fragment-checks-ignore.yml"),
        )],
    );
}

#[test]
fn postgres_explicit_columns_fragment_review_check_json_snapshot() {
    let rule = "postgres-explicit-columns";
    assert_saved_fixture(
        "postgres_explicit_columns_fragment_review",
        &[(
            "fragment_review",
            rules_path(rule, "fixture", "fragment-review"),
            rules_path(rule, "configs", "fragment-checks-ignore.yml"),
        )],
    );
}

#[test]
fn postgres_explicit_columns_narrowed_projections_check_json_snapshot() {
    let rule = "postgres-explicit-columns";
    assert_saved_fixture(
        "postgres_explicit_columns_narrowed_projections",
        &[
            (
                "narrowed_projections",
                rules_path(rule, "fixture", "narrowed-projections"),
                rules_path(rule, "configs", "narrowed-projections.yml"),
            ),
            (
                "cte_chain_scope",
                rules_path(rule, "fixture", "cte-chain-scope"),
                rules_path(rule, "configs", "cte-chain-scope.yml"),
            ),
            (
                "cte_review_boundaries",
                rules_path(rule, "fixture", "cte-chain-scope"),
                rules_path(rule, "configs", "cte-review-boundaries.yml"),
            ),
        ],
    );
}

#[test]
fn postgres_explicit_columns_lateral_alias_check_json_snapshot() {
    let rule = "postgres-explicit-columns";
    assert_saved_fixture(
        "postgres_explicit_columns_lateral_alias",
        &[(
            "lateral_alias",
            rules_path(rule, "fixture", "lateral-alias"),
            rules_path(rule, "configs", "lateral-alias.yml"),
        )],
    );
}

#[test]
fn postgres_explicit_columns_split_cte_body_check_json_snapshot() {
    let rule = "postgres-explicit-columns";
    assert_saved_fixture(
        "postgres_explicit_columns_split_cte_body",
        &[(
            "split_cte_body",
            rules_path(rule, "fixture", "split-cte-body"),
            rules_path(rule, "configs", "fragment-checks-ignore.yml"),
        )],
    );
}

#[test]
fn postgres_explicit_columns_lateral_star_helpers_check_json_snapshot() {
    let rule = "postgres-explicit-columns";
    assert_saved_fixture(
        "postgres_explicit_columns_lateral_star_helpers",
        &[(
            "lateral_star_helpers",
            rules_path(rule, "fixture", "lateral-star-helpers"),
            rules_path(rule, "configs", "lateral-star-helpers.yml"),
        )],
    );
}

#[test]
fn postgres_catalog_view_and_write_columns_snapshot() {
    use super::check_json_snapshot::assert_saved_fixture_report;

    let root = rules_path(
        "postgres-explicit-columns",
        "fixture",
        "catalog-view-writes",
    );
    let report = assert_saved_fixture_report(
        "postgres_catalog_view_and_write_columns",
        &[("catalog", root.clone(), root.join(".no-mistakes.yml"))],
        &[],
        &[],
    );
    let summary = &report["catalog"]["report"];
    let lines = |field: &str| {
        let mut lines: Vec<_> = summary[field]
            .as_array()
            .unwrap()
            .iter()
            .map(|finding| {
                (
                    finding["file"].as_str().unwrap(),
                    finding["line"].as_u64().unwrap(),
                )
            })
            .collect();
        lines.sort_unstable();
        lines
    };
    assert_eq!(
        lines("rules"),
        [
            ("migration-additive.sql", 1),
            ("migration-additive.sql", 3),
            ("migration-additive.sql", 3),
            ("migration-additive.sql", 4),
            ("migration-before-conditional.sql", 1),
            ("migration-conditional.sql", 2),
            ("migration-conditional.sql", 5),
            ("migration-conditional.sql", 7),
            ("migration-schemas.sql", 2),
            ("migration-temp.sql", 4),
            ("migration-temp.sql", 7),
            ("migration.sql", 3),
            ("queries.mts", 4),
            ("queries.mts", 5),
            ("queries.mts", 12),
            ("queries.mts", 13),
            ("queries.mts", 15),
            ("queries.mts", 16),
            ("queries.mts", 17),
            ("writes.sql", 1)
        ]
    );
    assert_eq!(
        lines("advisories"),
        [
            ("migration-conditional.sql", 3),
            ("queries.mts", 3),
            ("queries.mts", 6),
            ("queries.mts", 14)
        ]
    );
}

#[test]
fn postgres_generated_column_catalog_identity_snapshot() {
    let root = rules_path("postgres-explicit-columns", "fixture", "catalog-generated-identity");
    let reports = super::check_json_snapshot::assert_saved_fixture_report(
        "postgres_generated_column_catalog_identity",
        &[("catalog", root.clone(), root.join(".no-mistakes.yml"))],
        &[],
        &[],
    );
    let report = &reports["catalog"]["report"];
    let mut sites: Vec<_> = report["rules"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|entry| {
            let line = entry["line"].as_u64()?;
            (line >= 14).then(|| (line, entry["target"].as_str().unwrap()))
        })
        .collect();
    sites.sort_unstable();
    assert_eq!(
        sites,
        [
            (14, "derived"),
            (15, "derived"),
            (17, "unanalyzable"),
            (19, "derived"),
            (20, "derived"),
            (22, "derived"),
            (27, "unanalyzable"),
            (29, "derived"),
        ],
        "{report}"
    );
}

#[test]
fn postgres_generated_column_catalog_reports_invalid_catalogs() {
    let root = rules_path("postgres-explicit-columns", "fixture", "catalog-generated-identity");
    for (config, context, message) in [
        ("duplicate.yml", "duplicate.json", "duplicate table identity public.ledger"),
        ("missing.yml", "missing.json", "failed to read schemaCatalogPath"),
    ] {
        let output = std::process::Command::new(env!("CARGO_BIN_EXE_no-mistakes"))
            .args(["check", "--root"])
            .arg(&root)
            .args(["--config", config, "--jobs", "2", "--format", "json"])
            .output()
            .unwrap();
        assert!(!output.status.success());
        let error = String::from_utf8_lossy(&output.stderr);
        assert!(error.contains(context) && error.contains(message), "{error}");
    }
}

#[test]
fn postgres_catalog_view_and_system_column_ownership_snapshot() {
    use super::check_json_snapshot::assert_saved_fixture_report;

    let root = rules_path(
        "postgres-explicit-columns",
        "fixture",
        "catalog-view-ownership",
    );
    let report = assert_saved_fixture_report(
        "postgres_catalog_view_and_system_column_ownership",
        &[("catalog", root.clone(), root.join(".no-mistakes.yml"))],
        &[],
        &[],
    );
    let summary = &report["catalog"]["report"];
    let advisories = summary["advisories"].as_array().unwrap();
    assert_eq!(advisories.len(), 5, "{summary}");
    assert!(
        advisories
            .iter()
            .all(|row| row["rule"] != "postgres-bounded-statements"),
        "{summary}"
    );
    for line in [3, 5] {
        assert!(
            advisories.iter().any(|row| {
                row["file"] == "version.mts"
                    && row["line"] == line
                    && row["message"]
                        .as_str()
                        .unwrap()
                        .contains("unknown-relation-owner")
            }),
            "{summary}"
        );
    }
    for line in [3, 4] {
        assert!(
            advisories.iter().any(|row| {
                row["file"] == "uuid-version.mts"
                    && row["line"] == line
                    && row["rule"] == "postgres-no-transformed-uuid-predicates"
                    && row["message"]
                        .as_str()
                        .unwrap()
                        .contains("unresolved-column-owner")
            }),
            "{summary}"
        );
    }
    let uncertain_partition: Vec<_> = advisories
        .iter()
        .filter(|row| row["file"] == "predicate-keys.mts" && row["target"] == "partition-key")
        .map(|row| row["line"].as_u64().unwrap())
        .collect();
    assert_eq!(uncertain_partition, [7], "{summary}");
    let findings = summary["rules"].as_array().unwrap();
    let targets: Vec<_> = findings
        .iter()
        .filter(|finding| finding["rule"] == "postgres-no-transformed-uuid-predicates")
        .map(|finding| finding["target"].as_str().unwrap())
        .collect();
    assert_eq!(
        targets,
        [
            "typed_records.Key",
            "items.token",
            "partially_typed_records.token",
            "items.token",
        ],
        "{summary}"
    );
    let mut predicate_findings: Vec<_> = findings
        .iter()
        .filter(|row| row["file"] == "predicate-keys.mts")
        .map(|row| (row["line"].as_u64().unwrap(), row["import"].as_str().unwrap()))
        .collect();
    predicate_findings.sort_unstable();
    assert_eq!(predicate_findings, [(3, "v.key"), (4, "v.\"Key\""), (6, "p.tenant_id")], "{summary}");
}

#[test]
fn postgres_catalog_system_width_uncertainty_snapshot() {
    use super::check_json_snapshot::assert_saved_fixture_report;

    let root = rules_path("postgres-explicit-columns", "fixture", "system-width");
    let report = assert_saved_fixture_report(
        "postgres_catalog_system_width_uncertainty",
        &[
            ("width", root.clone(), root.join(".no-mistakes.yml")),
            (
                "inheritance",
                root,
                rules_path(
                    "postgres-explicit-columns",
                    "configs",
                    "system-inheritance-width.yml",
                ),
            ),
        ],
        &[],
        &[],
    );
    let summary = &report["width"]["report"];
    assert!(summary["rules"].as_array().unwrap().is_empty(), "{summary}");
    let mut widths: Vec<_> = summary["advisories"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|advisory| {
            advisory["message"]
                .as_str()
                .unwrap()
                .contains("unknown-relation-width")
        })
        .map(|advisory| advisory["line"].as_u64().unwrap())
        .collect();
    widths.sort_unstable();
    assert_eq!(widths, [3, 7], "{summary}");
    let inheritance = &report["inheritance"]["report"];
    assert!(inheritance["rules"].as_array().unwrap().is_empty());
    let advisories = inheritance["advisories"].as_array().unwrap();
    assert_eq!(advisories.len(), 1, "{inheritance}");
    assert!(advisories[0]["message"]
        .as_str()
        .unwrap()
        .contains("unknown-relation-width"));
}

#[test]
fn postgres_catalog_system_width_report_snapshot() {
    use super::check_json_snapshot::assert_saved_fixture_report;

    let root = rules_path("postgres-explicit-columns", "fixture", "system-width");
    let report = assert_saved_fixture_report(
        "postgres_catalog_system_width_report",
        &[("report", root.clone(), root.join("report.yml"))],
        &[],
        &[],
    );
    let rules = report["report"]["report"]["rules"].as_array().unwrap();
    let mut lines: Vec<_> = rules
        .iter()
        .filter(|entry| entry["file"] == "queries.mts")
        .map(|entry| entry["line"].as_u64().unwrap())
        .collect();
    lines.sort_unstable();
    assert_eq!(lines, [3, 7, 8], "{rules:?}");
}
