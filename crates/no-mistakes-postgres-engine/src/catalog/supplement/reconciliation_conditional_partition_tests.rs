use super::{
    migration_shape_projection, static_projection, supplement_from_file, tests::fixture_root,
    CatalogTreatment,
};
use crate::{test_support::FsSources, SchemaState};
use no_mistakes_postgres_sql::{extract_migration_facts, schema_state::PartitionParent};

#[test]
fn conditional_partition_attachment_withholds_exemption_for_both_candidate_parents() {
    let root = fixture_root().join("foreign-partition");
    let name = "conditional-partition-parents.sql";
    let sql = std::fs::read_to_string(root.join(name)).unwrap();
    let facts = extract_migration_facts(&sql);
    let state = SchemaState::from_named_files(&[(name, &facts)]);
    let catalog = static_projection(&state, Some("public")).unwrap();
    for (table, expected) in [("east", None), ("west", None), ("isolated", Some(true))] {
        let key = catalog
            .table(table)
            .unwrap()
            .partition_key
            .as_ref()
            .unwrap_or_else(|| panic!("missing key for {table}: {:?}", state.opaque_statements));
        assert_eq!(key.default_leaf_only, expected, "{table}");
    }
}

#[test]
fn conditional_partition_creation_respects_complete_catalog_omission_counts() {
    let root = fixture_root().join("foreign-partition");
    let name = "conditional-partition-create.sql";
    let sql = std::fs::read_to_string(root.join(name)).unwrap();
    let facts = extract_migration_facts(&sql);
    let state = SchemaState::from_named_files(&[(name, &facts)]);
    for (catalog, may_be_present) in [
        ("conditional-partition-absent.json", false),
        ("conditional-partition-omitted.json", true),
    ] {
        let supplement =
            supplement_from_file(&state, Some("public"), &root, catalog, &FsSources).unwrap();
        assert!(
            supplement.conflicts.is_empty(),
            "{:?}",
            supplement.conflicts
        );
        let projected = supplement.project(CatalogTreatment::Sql).unwrap();
        assert_eq!(projected.table("events_archive").is_some(), may_be_present);
        let shape = migration_shape_projection(&state, Some("public"), Some(&supplement)).unwrap();
        assert_eq!(shape.table("events_archive").is_some(), may_be_present);
    }
}

#[test]
fn unreplayed_partition_parent_leaves_child_presence_inconclusive() {
    let root = fixture_root().join("foreign-partition");
    let name = "unreplayed-partition-parent.sql";
    let sql = std::fs::read_to_string(root.join(name)).unwrap();
    let facts = extract_migration_facts(&sql);
    let state = SchemaState::from_named_files(&[(name, &facts)]);
    let supplement = supplement_from_file(
        &state,
        Some("public"),
        &root,
        "unreplayed-partition-parent.json",
        &FsSources,
    )
    .unwrap();
    assert!(
        supplement.conflicts.is_empty(),
        "{:?}",
        supplement.conflicts
    );
    let projection = supplement.project(CatalogTreatment::Sql).unwrap();
    let shape = migration_shape_projection(&state, Some("public"), Some(&supplement)).unwrap();
    for name in ["events_archive", "other_archive"] {
        assert!(state
            .relation("public", name)
            .unwrap()
            .possible_partition_leaf_parents()
            .any(|parent| matches!(
                parent,
                PartitionParent::Authored(name)
                    if name.schema.as_deref() == Some("archive_store") && name.name == "events"
            )));
        assert!(projection.table(name).is_some());
        assert!(shape.table(name).is_some());
    }
}

#[test]
fn catalog_confirms_absence_for_unomittable_partition_candidates() {
    let root = fixture_root().join("foreign-partition");
    let names = [
        "conditional-subpartition-absent.sql",
        "catalog-parent-leaf-absent.sql",
    ];
    let facts = names.map(|name| {
        let sql = std::fs::read_to_string(root.join(name)).unwrap();
        extract_migration_facts(&sql)
    });
    let state = SchemaState::from_named_files(&[(names[0], &facts[0]), (names[1], &facts[1])]);
    let supplement = supplement_from_file(
        &state,
        Some("public"),
        &root,
        "catalog-conditional-candidates.json",
        &FsSources,
    )
    .unwrap();
    assert!(
        supplement.conflicts.is_empty(),
        "{:?}",
        supplement.conflicts
    );
    let projection = supplement.project(CatalogTreatment::Sql).unwrap();
    let shape = migration_shape_projection(&state, Some("public"), Some(&supplement)).unwrap();
    for catalog in [&projection, &shape] {
        assert!(catalog.table("events_quarter").is_none());
        assert!(catalog.table("catalog_archive").is_none());
        assert!(catalog.table("events_rollup").is_some());
    }
}

#[test]
fn reused_unreplayed_partition_parent_name_cannot_prove_leaf_absence() {
    let root = fixture_root().join("foreign-partition");
    let name = "unreplayed-parent-reuse.sql";
    let sql = std::fs::read_to_string(root.join(name)).unwrap();
    let facts = extract_migration_facts(&sql);
    let state = SchemaState::from_named_files(&[(name, &facts)]);
    let supplement = supplement_from_file(
        &state,
        Some("public"),
        &root,
        "unreplayed-parent-reuse.json",
        &FsSources,
    )
    .unwrap();
    assert!(
        supplement.conflicts.is_empty(),
        "{:?}",
        supplement.conflicts
    );
    let projection = supplement.project(CatalogTreatment::Sql).unwrap();
    let shape = migration_shape_projection(&state, Some("public"), Some(&supplement)).unwrap();
    assert!(projection.table("catalog_archive").is_some());
    assert!(shape.table("catalog_archive").is_some());
}

#[test]
fn conditional_partition_attachment_to_unreplayed_child_withholds_parent_topology() {
    let root = fixture_root().join("foreign-partition");
    let name = "conditional-attach-unreplayed-child.sql";
    let sql = std::fs::read_to_string(root.join(name)).unwrap();
    let facts = extract_migration_facts(&sql);
    let state = SchemaState::from_named_files(&[(name, &facts)]);
    let parent = state.relation("public", "archive_events").unwrap();
    assert!(parent.coverage.columns.is_proven());
    assert!(!parent.coverage.partitions.is_proven());
    let isolated = state.relation("public", "isolated_events").unwrap();
    assert!(isolated.coverage.partitions.is_proven());
}

#[test]
fn views_reconcile_on_both_paths_of_a_conditional_partition_rename_and_cascade() {
    let root = fixture_root().join("foreign-partition");
    let name = "rename-view-cascade.sql";
    let sql = std::fs::read_to_string(root.join(name)).unwrap();
    let facts = extract_migration_facts(&sql);
    let state = SchemaState::from_named_files(&[(name, &facts)]);
    assert!(!state
        .relation("public", "archive_report")
        .unwrap()
        .view
        .as_ref()
        .unwrap()
        .has_proven_presence());
    for catalog in [
        "rename-view-cascade-committed.json",
        "rename-view-cascade-rolled-back.json",
    ] {
        let supplement =
            supplement_from_file(&state, Some("public"), &root, catalog, &FsSources).unwrap();
        assert!(
            supplement.conflicts.is_empty(),
            "{catalog}: {:?}",
            supplement.conflicts
        );
    }
}

#[test]
fn foreign_schema_move_guards_keep_local_tables_and_withhold_uncertain_foreign_facts() {
    let root = fixture_root().join("foreign-partition");
    let name = "foreign-schema-move-guards.sql";
    let sql = std::fs::read_to_string(root.join(name)).unwrap();
    let facts = extract_migration_facts(&sql);
    let state = SchemaState::from_named_files(&[(name, &facts)]);

    let local = state.relation("public", "local_rows").unwrap();
    assert!(local.coverage.all_proven());
    assert!(state.relation("archive_history", "local_rows").is_none());

    let remote = state.relation("public", "remote_rows").unwrap();
    assert!(!remote.coverage.partitions.is_proven());
    assert!(state.relation("archive_history", "remote_rows").is_none());
    assert_eq!(state.opaque_statements.len(), 1);
    assert_eq!(
        state.opaque_statements[0].target,
        Some(("public".into(), "remote_rows".into()))
    );
}
