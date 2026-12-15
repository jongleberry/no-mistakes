#[test]
fn postgres_table_shape_contradictory_leaf_count_check_json_snapshot() {
    let root = rules_path("postgres-table-shape", "fixture", "contradictory-leaf-count");
    super::check_json_snapshot::assert_saved_fixture_report(
        "postgres_table_shape_contradictory_leaf_count",
        &[("partition", root.clone(), root.join(".no-mistakes.yml"))],
        &[],
        &[],
    );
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
fn postgres_table_shape_retention_rename_check_json_snapshot() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/postgres/schema-supplement/foreign-partition");
    let report = super::check_json_snapshot::assert_saved_fixture_report(
        "postgres_table_shape_retention_rename",
        &[("retention", root.clone(), root.join("retention-rename.yml"))],
        &[],
        &[],
    );
    let findings = report["retention"]["report"]["rules"].as_array().unwrap();
    assert_eq!(findings.len(), 1);
    assert_eq!(findings[0]["target"], "table:sole_default");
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
            (
                "stale-filter",
                root.clone(),
                root.join("stale-filter.yml"),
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
