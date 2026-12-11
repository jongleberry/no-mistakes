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
