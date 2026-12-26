use super::check_json_snapshot::{assert_saved_fixture, rules_path};

#[path = "cli_postgres_snapshot_required_predicates/issue_7432.rs"]
mod issue_7432;
#[path = "cli_postgres_snapshot_required_predicates/runtime_tables.rs"]
mod runtime_tables;

const RULE: &str = "postgres-required-predicates";

#[test]
fn postgres_required_predicates_check_json_snapshot() {
    let cases = vec![
        case("missing_predicate", "fail", "topics-001.yml"),
        // Lines 2 and 3 are distinct findings for the same standalone read.
        case("standalone_table_lines", "fail", "standalone-table.yml"),
        // Both table-set arms must remain findings on topics.
        case("table_set_arms", "fail", "table-arms.yml"),
        case("required_predicate_passes", "pass", "topics-001.yml"),
        case("left_join_passes", "pass", "left-join.yml"),
        case("left_join_missing", "fail", "left-join.yml"),
        case("embedded_query", "fail-embedded", "embedded-query.yml"),
        case("empty_relations", "fail", "empty-relations.yml"),
        // CLI suppression of sql/disabled.sql. The pre-suppression count stays in honors_disable_comments.
        case("disabled_sql", "fail", "disabled-sql.yml"),
        // exclude drops the only selected statement.
        case("exclude_selected_sql", "fail", "exclude-001.yml"),
        case("include_selected_sql", "fail", "include-001.yml"),
        case("dynamic_unrecoverable", "fail-dynamic", "dynamic-query.yml"),
        case("dynamic_ignored", "fail-dynamic", "dynamic-ignore.yml"),
        case("unparseable_sql", "fail", "unparseable.yml"),
        case(
            "procedural_read_fails_closed",
            "procedural-read",
            "procedural-read.yml",
        ),
        case(
            "unprojected_procedural_sql",
            "procedural-uncertainty",
            "procedural-uncertainty.yml",
        ),
        case(
            "do_body_certification",
            "do-body-certification",
            "do-body-certification.yml",
        ),
        case(
            "do_guarded_certification",
            "do-guarded-certification",
            "do-body-certification.yml",
        ),
        case(
            "procedural_validation",
            "procedural-validation",
            "procedural-validation.yml",
        ),
        // The archived_by_id equality hint must mention `archived_by_id IS NULL` and requireColumns.
        case(
            "equality_is_null_hint",
            "fail-equality",
            "equality-archived.yml",
        ),
        // The unrelated query must not mention requireColumns.
        case(
            "equality_unrelated_no_hint",
            "fail-equality",
            "equality-unrelated.yml",
        ),
        // topics at line 9 and orders at line 17 must both remain.
        case("tagged_template", "fail-tagged", "tagged-template.yml"),
        // CLI suppression. The pre-suppression count of 2 stays in the unit test.
        case("tagged_suppressed", "fail-tagged", "tagged-suppressed.yml"),
        case(
            "imported_tag_unanalyzable",
            "fail-tagged",
            "imported-tag.yml",
        ),
        case(
            "trusted_named_tag",
            "fail-tagged",
            "trusted-imported-tag.yml",
        ),
        case(
            "untrusted_imported_tag",
            "fail-tagged",
            "base-imported-tag.yml",
        ),
        // Without a trusted tag the in-SQL directive does not suppress the unanalyzable finding.
        case(
            "untrusted_suppressed_tag",
            "fail-tagged",
            "base-suppressed-tag.yml",
        ),
        // CLI suppression once the tag is trusted. The pre-suppression anchor stays in the unit test.
        case(
            "trusted_suppressed_tag",
            "fail-tagged",
            "trusted-suppressed-tag.yml",
        ),
        case("other_module_tag", "fail-tagged", "other-module-tag.yml"),
        case("tag_subpath", "fail-tagged", "tag-subpath.yml"),
        case("tag_sibling", "fail-tagged", "tag-sibling.yml"),
        // Both document requirements must remain on line 9.
        case(
            "generic_argument_only",
            "fail-scoped-tagged",
            "generic-only.yml",
        ),
        // Both document requirements must remain on line 6.
        case(
            "leading_comment_only",
            "fail-scoped-tagged",
            "comment-only.yml",
        ),
        // Both document requirements must remain on line 6.
        case(
            "typed_parameter_executor",
            "fail-scoped-tagged",
            "typed-param-only.yml",
        ),
        // Both document requirements must remain on line 9.
        case(
            "all_triggers_combined",
            "fail-scoped-tagged",
            "combined.yml",
        ),
        // CLI suppression. The pre-suppression count of 2 stays in the unit test.
        case(
            "combined_suppressed",
            "fail-scoped-tagged",
            "combined-suppressed.yml",
        ),
        case("self_in_join", "deferred", "orders-self_in_join.yml"),
        case(
            "outer_right_join",
            "deferred",
            "orders-outer_right_join.yml",
        ),
        case("outer_full_join", "deferred", "orders-outer_full_join.yml"),
        case(
            "inner_left_join_passes",
            "deferred",
            "orders-inner_left_join_passes.yml",
        ),
        case(
            "self_unaliased_join_passes",
            "deferred",
            "orders-self_unaliased_join_passes.yml",
        ),
        // All four statement lines must remain findings.
        case(
            "query_expressions",
            "deferred",
            "orders-query_expressions.yml",
        ),
        case("cte_scope", "deferred", "orders-cte_scope.yml"),
        // Both UPDATE findings and both DELETE findings must remain.
        case("cte_mutations", "deferred", "orders-cte_mutations.yml"),
        // Both returning reads must remain findings.
        case("returning_reads", "deferred", "orders-returning_reads.yml"),
        case(
            "relation_locations",
            "deferred",
            "orders-relation_locations.yml",
        ),
        // public.events and archive.events must both remain.
        case(
            "qualified_partitions",
            "deferred",
            "qualified-partitions.yml",
        ),
        case("quoted_partition", "deferred", "quoted-partition.yml"),
        // The expression key is reported once, with account_id and missing physicalPartition.key.
        case("mixed_partition_keys", "deferred", "mixed-keys.yml"),
        // account_id must remain. The cannot-derive expression finding must be absent.
        case("mixed_allow", "deferred", "mixed-allow.yml"),
        // The stale partitionKeyExemptions entry and the stale allow entry must both remain.
        case("mixed_stale_allow", "deferred", "mixed-stale.yml"),
        // Lines 5, 7, and 9 must all remain on the host file.
        case("rebased_query_lines", "deferred", "rebased-queries.yml"),
        case("fail_kind", "columns", "columns-fail_kind.yml"),
        case("fail_join", "columns", "columns-fail_join.yml"),
        case("fail_or", "columns", "columns-fail_or.yml"),
        case("fail_delete", "columns", "columns-fail_delete.yml"),
        case("fail_self", "columns", "columns-fail_self.yml"),
        case("fail_insert", "columns", "columns-fail_insert.yml"),
        case("fail_null", "columns", "columns-fail_null.yml"),
        case("unknown_peer", "columns", "columns-unknown_peer.yml"),
        case(
            "peer_projection_no_catalog",
            "peer-projection-no-catalog",
            "peer-projection-no-catalog.yml",
        ),
        // Both the partition-key finding and the orders account_id finding must remain. repeated_scans_are_identical keeps the two-call identity.
        case(
            "ambiguous_columns",
            "columns",
            "columns-ambiguous_columns.yml",
        ),
        case("pass_eq", "columns", "columns-pass_eq.yml"),
        case("pass_any", "columns", "columns-pass_any.yml"),
        case("pass_join", "columns", "columns-pass_join.yml"),
        case("pass_or", "columns", "columns-pass_or.yml"),
        case("pass_update", "columns", "columns-pass_update.yml"),
        case("pass_in", "columns", "columns-pass_in.yml"),
        case("pass_cte", "columns", "columns-pass_cte.yml"),
        case("pass_qualified", "columns", "columns-pass_qualified.yml"),
        case(
            "pass_unqualified",
            "columns",
            "columns-pass_unqualified.yml",
        ),
        case("pass_between", "columns", "columns-pass_between.yml"),
        case("pass_bare", "columns", "columns-pass_bare.yml"),
        case("pass_unknown", "columns", "columns-pass_unknown.yml"),
        // CLI suppression. The pre-suppression non-empty count stays in suppression_directives_hide_sql_findings.
        case("suppress_next_line", "suppress", "suppress_next_line.yml"),
        // CLI suppression. The pre-suppression non-empty count stays in suppression_directives_hide_sql_findings.
        case("suppress_line", "suppress", "suppress_line.yml"),
        // CLI suppression. The pre-suppression non-empty count stays in suppression_directives_hide_sql_findings.
        case("suppress_file", "suppress", "suppress_file.yml"),
        case("textual_require", "fail", "textual-require.yml"),
        // Messages must not contain "partition key".
        case("partition_keys_off", "columns", "partition-keys-off.yml"),
        // The schema.json expression-key finding must remain.
        case(
            "expression_partition_key",
            "expression",
            "expression-key.yml",
        ),
        case("expression_exempt", "expression", "expression-exempt.yml"),
        case("stale_exemption", "stale-exemption", "stale-exemption.yml"),
        // Neither "cannot derive" nor a stale allow entry may appear.
        case("allow_reviewed", "allow", "allow-reviewed.yml"),
        // The stale allow entry and the cannot-derive finding must both remain.
        case("allow_stale", "allow", "allow-stale.yml"),
        // Post-suppression report: the caller finding and both helper imports must remain. The pre-suppression count of 5 stays in the unit test.
        case(
            "variant_merged_suppression",
            "variant-merged-suppression",
            "variant-merged.yml",
        ),
        (
            "prepared_plain_clause",
            rules_path(RULE, "variants", "prepared-plain-clause"),
            rules_path(RULE, "variants", "prepared-plain-clause/.no-mistakes.yml"),
        ),
    ];
    assert_saved_fixture("postgres_required_predicates", &cases);
}

fn case<'a>(
    label: &'a str,
    fixture: &'a str,
    config: &'a str,
) -> (&'a str, std::path::PathBuf, std::path::PathBuf) {
    (
        label,
        rules_path(RULE, "fixture", fixture),
        rules_path(RULE, "configs", config),
    )
}

#[test]
fn postgres_required_predicates_index_probes_check_json_snapshot() {
    for shape in [
        "constant",
        "literal",
        "cast",
        "parameter",
        "nested",
        "unordered",
        "same-line",
        "cte",
        "embedded",
        "low-embedded",
        "controls",
        "boolean",
        "no-catalog",
        "no-index",
        "partial-index",
        "expression-index",
        "index-not-valid",
        "index-not-ready",
        "index-not-live",
        "off",
    ] {
        let root = rules_path(RULE, "fixture", "index-probes");
        assert_saved_fixture(
            &format!("postgres_required_predicates_index_probes_{shape}"),
            &[(shape, root.clone(), root.join(format!("{shape}.yml")))],
        );
    }
}

#[test]
fn postgres_nullable_executors_check_json_snapshot() {
    let root = rules_path(RULE, "fixture", "nullable-executors");
    let cases =
        ["low", "max"].map(|effort| (effort, root.clone(), root.join(format!("{effort}.yml"))));
    let report = super::check_json_snapshot::assert_saved_fixture_report(
        "postgres_nullable_executors",
        &cases,
        &[],
        &["--include-sql-verdicts"],
    );
    assert!(report.to_string().contains("account_id"));
}

#[test]
fn nullable_executor_queries_are_checked_at_each_call_in_both_efforts() {
    let root = rules_path(RULE, "fixture", "nullable-executors");
    for effort in ["low", "max"] {
        let output = std::process::Command::new(env!("CARGO_BIN_EXE_no-mistakes"))
            .args([
                "check",
                "--format",
                "json",
                "--include-sql-verdicts",
                "--root",
            ])
            .arg(&root)
            .arg("--config")
            .arg(root.join(format!("{effort}.yml")))
            .output()
            .unwrap();
        let report: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
        for file in [
            "direct.ts",
            "callable.ts",
            "subpath.ts",
            "null.ts",
            "pool.ts",
            "pool-subpath.ts",
            "top-direct.ts",
            "top-subpath.ts",
            "top-pool.ts",
            "top-pool-subpath.ts",
            "optional-query.ts",
        ] {
            let rows = report["rules"]
                .as_array()
                .unwrap()
                .iter()
                .filter(|row| row["file"] == file)
                .collect::<Vec<_>>();
            assert_eq!(rows.len(), 2, "{effort}/{file}: {report}");
            assert!(
                rows.iter().all(|row| row["target"] == "items"),
                "{effort}/{file}: {report}"
            );
        }
        for file in ["direct.ts", "pool.ts", "callable.ts", "optional-query.ts"] {
            let verdicts = report["sqlVerdicts"]
                .as_array()
                .unwrap()
                .iter()
                .filter(|row| row["file"] == file)
                .collect::<Vec<_>>();
            assert!(
                verdicts.iter().any(|row| row["status"] == "proven-clear"),
                "{effort}/{file}: {report}"
            );
            assert!(
                verdicts
                    .iter()
                    .all(|row| row["status"] != "abstain" && row["advisory"] == false),
                "{effort}/{file}: {report}"
            );
        }
        for file in ["controls.ts", "literal-assignments.ts"] {
            let controls = report["sqlVerdicts"]
                .as_array()
                .unwrap()
                .iter()
                .filter(|row| row["file"] == file)
                .collect::<Vec<_>>();
            assert!(!controls.is_empty(), "{report}");
            assert!(
                controls.iter().all(|row| row["status"] == "abstain"),
                "{report}"
            );
        }
    }
}

#[test]
fn postgres_unproven_member_query_sites_check_json_snapshot() {
    let root = rules_path(RULE, "fixture", "unproven-query-sites");
    let reports = super::check_json_snapshot::assert_saved_fixture_report(
        "postgres_unproven_member_query_sites",
        &[("unproven", root.clone(), root.join(".no-mistakes.yml"))],
        &[],
        &[],
    );
    let report = &reports["unproven"]["report"];
    assert_eq!(report["unprovenMemberQuerySql"], 2, "{report}");
    assert_eq!(
        report["unprovenMemberQuerySites"],
        serde_json::json!([
            {"file": "src/a-direct.ts", "line": 2, "receiver": "context.db",
             "reason": "db: object is not a configured executor",
             "sourceLine": "context.db[\"query\"](\"SELECT id FROM users\");"},
            {"file": "src/b-relative.ts", "line": 4, "receiver": "client", "reason": "object is not a configured executor",
             "sourceLine": "client.query(\"SELECT id FROM users\");"}
        ]),
        "{report}"
    );
}

#[test]
fn postgres_required_predicates_view_aliases_check_json_snapshot() {
    assert_saved_fixture(
        "postgres_required_predicates_view_aliases",
        &[case(
            "view_column_aliases",
            "columns",
            "columns-view-aliases.yml",
        )],
    );
}

#[test]
fn postgres_required_predicates_default_only_partition_check_json_snapshot() {
    let root = rules_path(RULE, "fixture", "default-only-partition");
    let cases =
        ["replay", "catalog"].map(|mode| (mode, root.clone(), root.join(format!("{mode}.yml"))));
    let reports = super::check_json_snapshot::assert_saved_fixture_report(
        "postgres_required_predicates_default_only_partition",
        &cases,
        &[],
        &["--include-sql-verdicts"],
    );
    for mode in ["replay", "catalog"] {
        let rules = reports[mode]["report"]["rules"].as_array().unwrap();
        let mut targets: Vec<_> = rules
            .iter()
            .map(|rule| rule["target"].as_str().unwrap())
            .collect();
        targets.sort_unstable();
        assert_eq!(targets, ["nested_events", "ranged_events"], "{mode}");
    }
}

#[path = "cli_postgres_snapshot_required_predicates/partition_review.rs"]
mod partition_review;

#[test]
fn postgres_required_predicates_uncertain_ownership_check_json_snapshot() {
    let root = rules_path(RULE, "fixture", "uncertain-ownership");
    let cases = ["advise", "fail", "ignore", "embedded", "embedded-fail"]
        .map(|mode| (mode, root.clone(), root.join(format!("{mode}.yml"))));
    super::check_json_snapshot::assert_saved_fixture_report(
        "postgres_required_predicates_uncertain_ownership",
        &cases,
        &[],
        &["--include-sql-verdicts"],
    );
}

#[test]
fn postgres_required_predicates_foreign_partition_check_json_snapshot() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/postgres/schema-supplement/foreign-partition");
    let cases = [
        "replay",
        "rollback",
        "catalog-rollback",
        "replacement-replay",
        "replacement-catalog",
        "table-rollback-replay",
        "table-rollback-catalog",
    ]
    .map(|mode| (mode, root.clone(), root.join(format!("{mode}.yml"))));
    let reports = super::check_json_snapshot::assert_saved_fixture_report(
        "postgres_required_predicates_foreign_partition",
        &cases,
        &[],
        &["--include-sql-verdicts"],
    );
    for (mode, expected) in [
        ("replay", &["events", "ranged_events"][..]),
        ("rollback", &["events"][..]),
        ("catalog-rollback", &["events"][..]),
        ("replacement-replay", &["events"][..]),
        ("replacement-catalog", &["events"][..]),
        (
            "table-rollback-replay",
            &[
                "attached_events",
                "created_events",
                "detached_events",
                "dropped_events",
            ][..],
        ),
        (
            "table-rollback-catalog",
            &[
                "attached_events",
                "created_events",
                "detached_events",
                "dropped_events",
            ][..],
        ),
    ] {
        let rules = reports[mode]["report"]["rules"].as_array().unwrap();
        let mut targets: Vec<_> = rules
            .iter()
            .map(|rule| rule["target"].as_str().unwrap())
            .collect();
        targets.sort_unstable();
        assert_eq!(targets, expected, "{mode}");
    }
}

#[test]
fn postgres_required_predicates_partition_catalog_parity_check_json_snapshot() {
    let root = rules_path(RULE, "fixture", "partition-catalog-parity");
    let cases =
        ["catalog", "replay"].map(|mode| (mode, root.clone(), root.join(format!("{mode}.yml"))));
    assert_saved_fixture(
        "postgres_required_predicates_partition_catalog_parity",
        &cases,
    );
}
