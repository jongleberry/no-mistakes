use super::check_json_snapshot::{assert_saved_fixture, assert_saved_fixture_report, rules_path};
use std::path::PathBuf;

fn catalog() -> PathBuf {
    rules_path(
        "postgres-table-shape",
        "../../../fixtures/postgres",
        "table-shape",
    )
}

#[test]
fn postgres_table_shape_check_json_snapshot() {
    let rule = "postgres-table-shape";
    let root = catalog();
    let config = |name: &str| rules_path(rule, "configs", name);
    let fixture = |name| rules_path(rule, "fixture", name);
    let fail = fixture("fail");
    let suppression_config = fail.join(".no-mistakes.yml");
    // valid_examples_and_edges_pass and reports_every_specified_finding_text
    // share main. empty_shapes_report_nothing_and_runs_match's equality is the
    // jobs 1 vs 2 check on main; the empty catalog is empty_shapes.
    // Absent tables: order_revisions, orders, article_votes, thread_votes,
    // order_status_changes, split_changes, qualified_changes, email_work_items,
    // domain_events, report_export_cursors, search_reindex_cursors,
    // billing_reconciliation_cursors, only_revisions, vendor_sync_history,
    // nullable_revisions, ref_pattern. Absent phrases: "primary key column job"
    // and "table:draft_changes: foreign key on changed_by_id must reference".
    // Required texts from reports_every_specified_finding_text stay in main.
    assert_saved_fixture(
        "postgres_table_shape",
        &[
            ("main", root.clone(), config("main.yml")),
            // alpha and beta missing columns, plus banned pattern ^orders$.
            (
                "edge_two_shapes",
                root.clone(),
                config("edge-two-shapes.yml"),
            ),
            ("edge_unchecked", root.clone(), config("edge-unchecked.yml")),
            (
                "edge_ref_pattern",
                root.clone(),
                config("edge-ref-pattern.yml"),
            ),
            // FOR EACH STATEMENT trigger executing fn_reject_mutation().
            (
                "edge_statement_trigger",
                root.clone(),
                config("edge-statement-trigger.yml"),
            ),
            // column revised_by_id must be nullable.
            ("edge_nullable", root.clone(), config("edge-nullable.yml")),
            ("empty_shapes", root.clone(), config("empty-shapes.yml")),
            // table:order_history: is absent. Stale allow entry table:missing
            // remains.
            ("allow_stale", root.clone(), config("allow-stale.yml")),
            // "keyed" is absent. Remain: (shape empty) no primary key,
            // (shape triggers) no BEFORE UPDATE FOR EACH ROW trigger,
            // (shape not_fk) owner_id must not be a foreign key,
            // (shape other) foreign key on owner_id must reference,
            // and "no column matches ^absent$ with nullable".
            // (shape quoted) is absent.
            ("column_lists", root.clone(), config("column-lists.yml")),
            // Exact message includes "edges.json: table:empty_key: use a real key".
            ("custom_message", root.clone(), config("custom-message.yml")),
            (
                "include_misses_catalog",
                root.clone(),
                config("include-misses.yml"),
            ),
            // Remain: no column matches ^note$ with type uuid; ^note$ with
            // NOT NULL; ^owner_id$ with not a foreign key; ^absent$ with a
            // foreign key, ON DELETE CASCADE; no AFTER INSERT FOR EACH ROW
            // trigger executing a"b(); no BEFORE TRUNCATE FOR EACH STATEMENT
            // trigger executing fn_trunc().
            (
                "pattern_diagnostics",
                root,
                config("pattern-diagnostics.yml"),
            ),
            ("unsuppressed", fail, suppression_config.clone()),
            (
                "line_disable",
                fixture("line-disable"),
                suppression_config.clone(),
            ),
            ("file_disable", fixture("file-disable"), suppression_config),
        ],
    );
}

#[test]
fn postgres_table_shape_comment_evidence_check_json_snapshot() {
    let rule = "postgres-table-shape";
    let root = rules_path(rule, "fixture", "comment-evidence");
    let report = super::check_json_snapshot::assert_saved_fixture_report(
        "postgres_table_shape_comment_evidence",
        &[
            (
                "comment_evidence",
                root.clone(),
                root.join(".no-mistakes.yml"),
            ),
            (
                "invalid_match_column",
                root.clone(),
                rules_path(rule, "configs", "comment-empty-column.yml"),
            ),
            (
                "invalid_reason_token",
                root,
                rules_path(rule, "configs", "comment-invalid-token.yml"),
            ),
        ],
        &[],
        &[],
    );
    let findings = report["comment_evidence"]["report"]["rules"]
        .as_array()
        .unwrap();
    let targets: Vec<_> = findings
        .iter()
        .map(|finding| finding["target"].as_str().unwrap())
        .collect();
    assert_eq!(targets, ["table:pending_cursors", "table:work_missing"]);
    assert_eq!(report["invalid_match_column"]["exitCode"], 2);
    assert_eq!(report["invalid_reason_token"]["exitCode"], 2);
}

#[test]
fn postgres_table_shape_default_only_range_partition_check_json_snapshot() {
    let root = rules_path("postgres-table-shape", "fixture", "default-only-range");
    let report = super::check_json_snapshot::assert_saved_fixture_report(
        "postgres_table_shape_default_only_range_partition",
        &[("partition", root.clone(), root.join(".no-mistakes.yml"))],
        &[],
        &[],
    );
    let findings = report["partition"]["report"]["rules"].as_array().unwrap();
    let targets: Vec<_> = findings
        .iter()
        .map(|finding| finding["target"].as_str().unwrap())
        .collect();
    let expected = ["table:audit_events", "table:legacy_events", "table:nested_events"];
    assert_eq!(targets, expected);
}

#[test]
fn postgres_table_shape_duplicate_column_sets_check_json_snapshot() {
    let root = rules_path("postgres-table-shape", "fixture", "duplicate-column-sets");
    let report = super::check_json_snapshot::assert_saved_fixture_report(
        "postgres_table_shape_duplicate_column_sets",
        &[("duplicates", root.clone(), root.join(".no-mistakes.yml"))],
        &[],
        &[],
    );
    let advisories = report["duplicates"]["report"]["advisories"]
        .as_array()
        .unwrap();
    assert_eq!(advisories.len(), 1);
    assert_eq!(advisories[0]["target"], "table:backfill_cursors");
    assert_eq!(report["duplicates"]["exitCode"], 0);
}

#[test]
fn postgres_table_shape_discriminant_triggers_check_json_snapshot() {
    let root = rules_path("postgres-table-shape", "fixture", "discriminant-triggers");
    let report = super::check_json_snapshot::assert_saved_fixture_report(
        "postgres_table_shape_discriminant_triggers",
        &[("guards", root.clone(), root.join(".no-mistakes.yml"))],
        &[],
        &[],
    );
    let findings = report["guards"]["report"]["rules"].as_array().unwrap();
    let targets: Vec<_> = findings
        .iter()
        .map(|finding| finding["target"].as_str().unwrap())
        .collect();
    assert_eq!(
        targets,
        [
            "trigger:jobs.bare_reversed_guard",
            "trigger:jobs.dollar_guard",
            "trigger:jobs.escaped_guard",
            "trigger:jobs.raise_alias_guard",
            "trigger:jobs.typed_guard"
        ]
    );
}

#[test]
fn postgres_table_shape_duplicate_count_owners_check_json_snapshot() {
    let root = rules_path("postgres-table-shape", "fixture", "count-owners");
    let report = super::check_json_snapshot::assert_saved_fixture_report(
        "postgres_table_shape_duplicate_count_owners",
        &[
            ("counts", root.clone(), root.join(".no-mistakes.yml")),
            (
                "unknown-writer",
                root.clone(),
                root.join("unknown-writer.yml"),
            ),
            (
                "updatable-view",
                root.clone(),
                root.join("updatable-view.yml"),
            ),
            (
                "partition-leaf",
                root.clone(),
                root.join("partition-leaf.yml"),
            ),
            (
                "ancestor-update",
                root.clone(),
                root.join("ancestor-update.yml"),
            ),
            (
                "callable-table-source",
                root.clone(),
                root.join("callable-table-source.yml"),
            ),
        ],
        &[],
        &[],
    );
    let advisories = report["counts"]["report"]["advisories"].as_array().unwrap();
    assert_eq!(advisories.len(), 1);
    assert_eq!(advisories[0]["target"], "column:projects.live_count");
    assert!(advisories[0]["message"]
        .as_str()
        .unwrap()
        .contains("trigger live_count_task on tasks"));
    assert_eq!(report["counts"]["exitCode"], 0);
    assert!(advisories[0]["message"]
        .as_str()
        .unwrap()
        .contains("deletes and key changes can make these counts diverge"));
    let targets_of = |key: &str| -> std::collections::BTreeSet<&str> {
        report[key]["report"]["advisories"]
            .as_array()
            .unwrap()
            .iter()
            .map(|advisory| advisory["target"].as_str().unwrap())
            .collect()
    };
    let diagnostics = report["unknown-writer"]["report"]["advisories"]
        .as_array()
        .unwrap();
    for advisory in diagnostics {
        assert!(advisory["message"]
            .as_str()
            .unwrap()
            .contains("is unanalyzable"));
    }
    assert_eq!(
        targets_of("unknown-writer"),
        std::collections::BTreeSet::from([
            "trigger:issues.computed_view_writer",
            "trigger:issues.declared_writer",
            "trigger:issues.exception_writer",
            "trigger:issues.foreign_writer",
            "trigger:issues.function_writer",
            "trigger:issues.materialized_view_writer",
            "trigger:issues.opaque_writer",
            "trigger:issues.qualified_view_writer",
            "trigger:issues.unqualified_view_writer",
            "trigger:issues.unresolved_target_writer",
            "trigger:issues.unresolved_writer",
            "view:broken_totals",
        ])
    );
    assert_eq!(
        targets_of("updatable-view"),
        std::collections::BTreeSet::from(["column:projects.preserved_count"])
    );
    assert_eq!(
        targets_of("partition-leaf"),
        std::collections::BTreeSet::from(["column:projects.preserved_count"])
    );
    assert_eq!(
        targets_of("ancestor-update"),
        std::collections::BTreeSet::from([
            "column:child_projects.only_count",
            "column:child_projects.preserved_count",
        ])
    );
    for advisory in report["callable-table-source"]["report"]["advisories"]
        .as_array()
        .unwrap()
    {
        assert!(advisory["message"]
            .as_str()
            .unwrap()
            .contains("is unanalyzable"));
    }
    assert_eq!(
        targets_of("callable-table-source"),
        std::collections::BTreeSet::from([
            "trigger:tasks.delete_using_table_fn",
            "trigger:tasks.from_table_fn",
            "trigger:tasks.lateral_table_fn",
            "trigger:tasks.sql_table_fn",
            "trigger:tasks.update_from_table_fn",
        ])
    );
}

#[test]
fn postgres_table_shape_catalog_usage_check_json_snapshot() {
    let root = rules_path("postgres-table-shape", "fixture", "catalog-usage");
    let renamed = rules_path("postgres-table-shape", "fixture", "renamed-view-write-only");
    let report = super::check_json_snapshot::assert_saved_fixture_report(
        "postgres_table_shape_catalog_usage",
        &[
            ("usage", root.clone(), root.join(".no-mistakes.yml")),
            (
                "insert_row",
                root.clone(),
                root.join("insert-row-queries.yml"),
            ),
            ("merge", root.clone(), root.join("merge-queries.yml")),
            ("natural", root.clone(), root.join("natural-queries.yml")),
            ("table", root.clone(), root.join("table-queries.yml")),
            ("whole_row", root.clone(), root.join("row-queries.yml")),
            ("scoped", root.clone(), root.join("scoped-queries.yml")),
            ("renamed", renamed.clone(), renamed.join(".no-mistakes.yml")),
            ("renamed_scoped", renamed.clone(), renamed.join("scoped.yml")),
        ],
        &[],
        &[],
    );
    let advisories = report["usage"]["report"]["advisories"].as_array().unwrap();
    let targets: std::collections::BTreeSet<_> = advisories
        .iter()
        .map(|advisory| advisory["target"].as_str().unwrap())
        .collect();
    assert_eq!(
        targets,
        std::collections::BTreeSet::from([
            "column:cached_jobs.stale_value",
            "column:jobs.audit_note",
            "column:jobs.composed",
            "column:jobs.copy_import",
            "column:jobs.legacy_name",
            "column:jobs.routine_audit",
            "column:locked_jobs.lock_key",
            "enum:retired_state",
            "function:public.retired_name()",
            "table:retired_jobs",
        ])
    );
    assert_eq!(report["usage"]["exitCode"], 0);
    let scoped: std::collections::BTreeSet<_> = report["scoped"]["report"]["advisories"]
        .as_array()
        .unwrap()
        .iter()
        .map(|advisory| advisory["target"].as_str().unwrap())
        .collect();
    assert_eq!(
        scoped,
        std::collections::BTreeSet::from([
            "column:named_import.loaded",
            "column:named_import.unseen",
            "column:secondary_items.write_only",
            "table:retired_shadow",
        ])
    );
    for case in ["insert_row", "merge", "natural", "table", "whole_row"] {
        assert_eq!(report[case]["report"]["advisories"], serde_json::json!([]));
    }
    assert!(report["renamed"]["report"]["incomplete"].is_null());
    let renamed_targets: Vec<_> = report["renamed"]["report"]["rules"]
        .as_array()
        .unwrap()
        .iter()
        .map(|finding| finding["target"].as_str().unwrap())
        .collect();
    assert_eq!(renamed_targets, ["column:widgets.payload", "table:widgets"]);
    assert_eq!(report["renamed_scoped"]["exitCode"], 1);
}

#[test]
fn postgres_table_shape_catalog_usage_errors_check_json_snapshot() {
    let root = rules_path("postgres-table-shape", "fixture", "catalog-usage");
    let evidence = root.with_file_name("write-only-view-evidence-location");
    let view_case = |case, config| (case, evidence.clone(), evidence.join(config));
    let report = super::check_json_snapshot::assert_saved_fixture_report(
        "postgres_table_shape_catalog_usage_errors",
        &[
            (
                "incomplete",
                root.clone(),
                root.join("incomplete-queries.yml"),
            ),
            ("invalid", root.clone(), root.join("invalid-queries.yml")),
            ("missing", root.clone(), root.join("missing-queries.yml")),
            ("routine", root.clone(), root.join("broken-routine.yml")),
            ("bodyless", root.clone(), root.join("bodyless-routine.yml")),
            (
                "unspecified",
                root.clone(),
                root.join("unspecified-queries.yml"),
            ),
            view_case("view_replay", ".no-mistakes.yml"),
            view_case("view_catalog_only", "catalog-only.yml"),
        ],
        &[],
        &[],
    );
    for case in ["incomplete", "missing", "routine", "bodyless"] {
        assert_eq!(report[case]["exitCode"], 1, "{case}: {}", report[case]);
        assert_eq!(
            report[case]["report"]["incomplete"][0]["consumer"],
            "postgres-table-shape"
        );
    }
    for case in ["invalid", "unspecified"] {
        assert_eq!(report[case]["exitCode"], 2, "{case}: {}", report[case]);
    }
}

#[test]
fn postgres_table_shape_implicit_sql_routines_check_json_snapshot() {
    let root = rules_path("postgres-table-shape", "fixture", "implicit-sql-routines");
    assert_saved_fixture(
        "postgres_table_shape_implicit_sql_routines",
        &[("routines", root.clone(), root.join(".no-mistakes.yml"))],
    );
}

#[test]
fn postgres_table_shape_multilevel_partition_usage_check_json_snapshot() {
    let root = rules_path(
        "postgres-table-shape",
        "fixture",
        "multilevel-partition-usage",
    );
    assert_saved_fixture(
        "postgres_table_shape_multilevel_partition_usage",
        &[("partitions", root.clone(), root.join(".no-mistakes.yml"))],
    );
}


#[test]
fn postgres_table_shape_ambiguous_allow_check_json_snapshot() {
    let root = rules_path("postgres-table-shape", "fixture", "ambiguous-column-allow");
    assert_saved_fixture(
        "postgres_table_shape_ambiguous_allow",
        &[("ambiguous", root.clone(), root.join(".no-mistakes.yml"))],
    );
}

#[test]
fn postgres_group_a_rules_locate_migration_findings() {
    let root = rules_path("postgres-table-shape", "fixture", "migration-shape");
    let report = assert_saved_fixture_report(
        "postgres_group_a_migrations",
        &[("all_rules", root.clone(), root.join(".no-mistakes.yml"))],
        &[],
        &["--skip", "requires:schemaCatalogPath"],
    );
    let case = &report["all_rules"];
    assert_eq!(case["exitCode"], 1);
    assert_eq!(case["report"]["warnings"], serde_json::json!([]));
    let findings: Vec<_> = ["rules", "advisories"]
        .into_iter()
        .flat_map(|key| case["report"][key].as_array().unwrap())
        .collect();
    let rules: std::collections::BTreeSet<_> = findings
        .iter()
        .map(|finding| finding["rule"].as_str().unwrap())
        .collect();
    assert_eq!(rules.len(), 12, "{rules:?}");
    assert!(findings.iter().all(|finding| {
        finding["file"].as_str().unwrap().starts_with("migrations/")
            && finding["sourceLine"].is_string()
    }), "{findings:#?}");
    let array: Vec<_> = findings.iter().filter(|finding| finding["rule"] == "postgres-array-columns").collect();
    assert_eq!(array.len(), 1, "{array:#?}");
    assert_eq!(array[0]["sourceLine"], "ALTER TABLE \"order\" ADD COLUMN tags text[];");
}

#[test]
fn postgres_group_a_supplement_fills_unknown_shapes_only() {
    let root = rules_path("postgres-table-shape", "fixture", "migration-shape-supplement");
    let report = assert_saved_fixture_report(
        "postgres_group_a_supplement",
        &[
            ("supplemented", root.clone(), root.join(".no-mistakes.yml")),
            ("no_audit", root.clone(), root.join("no-audit.yml")),
            ("static", root.clone(), root.join("static.yml")),
        ],
        &[],
        &[],
    );
    let supplemented = report["supplemented"]["report"]["rules"].as_array().unwrap();
    let migration = report["static"]["report"]["rules"].as_array().unwrap();
    assert_eq!(migration.len(), 1, "{migration:#?}");
    assert_eq!(migration[0]["target"], "column:orders.active");
    assert_eq!(migration[0]["line"], 2);
    assert_eq!(supplemented.len(), 2, "{supplemented:#?}");
    assert_eq!(supplemented[0], migration[0]);
    assert_eq!(supplemented[1]["target"], "column:archived_orders.active");
    assert_eq!(supplemented[1]["line"], 6);
    assert_eq!(report["no_audit"], report["supplemented"]);
}
