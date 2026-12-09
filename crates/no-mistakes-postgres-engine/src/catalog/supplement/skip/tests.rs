use super::super::tests::fixture_root;
use super::super::{supplement_from_file, CatalogTreatment};
use super::{CatalogConflict, SkippedObjects};
use crate::catalog::snapshot::{
    Snapshot, SnapshotForeignKey, SnapshotIndex, SnapshotIndexKey, SnapshotPrimaryKey,
    SnapshotTable,
};
use crate::{test_support::FsSources, SchemaProvenance, SchemaState};
use no_mistakes_postgres_sql::{extract_migration_facts, SchemaCoverageCategory};
use std::collections::BTreeMap;

#[test]
fn skip_treatment_clears_dangling_hierarchy_links_matches_fk_identities_and_keeps_include_pk() {
    let root = fixture_root();
    let file = "skip-relation-links.sql";
    let facts = extract_migration_facts(&std::fs::read_to_string(root.join(file)).unwrap());
    let state = SchemaState::from_named_files(&[(file, &facts)]);
    let result = supplement_from_file(
        &state,
        Some("public"),
        &root,
        "skip-relation-links-catalog.json",
        &FsSources,
    )
    .unwrap();
    let skipped = result.project(CatalogTreatment::Skip).unwrap();

    assert!(skipped.table("parents").is_none());
    assert!(skipped.table("part_parent").is_none());
    assert!(skipped.table("part_child").is_none());
    assert!(skipped.has_skipped_table("part_child"));
    assert!(skipped.logical_tables().all(|t| t.name != "part_child"));
    assert_eq!(
        skipped.table("inh_child").unwrap().inherited_from,
        vec!["kept_parent".to_string()]
    );

    let fk_child = skipped.table("fk_child").unwrap();
    let remaining_fks: Vec<_> = fk_child
        .foreign_keys
        .iter()
        .map(|fk| fk.name.as_str())
        .collect();
    assert_eq!(remaining_fks, ["fk_ok"], "{:?}", fk_child.foreign_keys);
    let skipped_objs = skipped.skipped();
    assert!(skipped_objs.dropped_foreign_key("fk_child", "parent_id"));
    assert!(skipped_objs.dropped_foreign_key("fk_child", "target_code"));
    assert!(!skipped_objs.dropped_foreign_key("fk_child", "ok_id"));

    let include_pk = skipped.table("include_pk").unwrap();
    assert_eq!(include_pk.primary_key, Some(vec!["id".to_string()]));
    assert!(!skipped_objs.dropped_primary_key("include_pk"));
    assert_eq!(include_pk.indexes.len(), 1, "{:?}", include_pk.indexes);
    assert_eq!(include_pk.indexes[0].name, "include_pk_pkey");
    assert!(include_pk.indexes[0].primary);
    assert_eq!(include_pk.check_constraints.len(), 1);
}

#[test]
fn runtime_table_shapes_respect_skip_and_match_whole_names_with_regex_comments() {
    use crate::catalog::RuntimeTablePatterns;

    let root = fixture_root();
    let file = "skip-relation-links.sql";
    let facts = extract_migration_facts(&std::fs::read_to_string(root.join(file)).unwrap());
    let state = SchemaState::from_named_files(&[(file, &facts)]);
    let result = supplement_from_file(
        &state,
        Some("public"),
        &root,
        "skip-relation-links-catalog.json",
        &FsSources,
    )
    .unwrap();
    let mut catalog = result.project(CatalogTreatment::Skip).unwrap();
    let declarations = std::fs::read_to_string(root.join("runtime-table-patterns.json")).unwrap();
    let declarations = serde_json::from_str::<Vec<_>>(&declarations).unwrap();
    catalog.bind_runtime_tables(&RuntimeTablePatterns::compile(&declarations).unwrap());

    assert!(catalog.has_skipped_table("part_child"));
    assert!(catalog.relation_columns("part_child").is_none());
    assert!(catalog.skipped().has_column("col_target", "code"));
    assert!(catalog.relation_columns("generated_target").is_none());
    let columns = catalog.relation_columns("kept_monthly").unwrap();
    assert_eq!(columns.len(), 1);
    assert_eq!(columns[0].name, "id");
    assert!(catalog.relation_columns("kept_monthly_archive").is_none());
    assert!(catalog.relation_columns("old_kept_month").is_none());
}

#[test]
fn apply_matches_qualified_and_bare_relation_targets_directly() {
    let mut snapshot = Snapshot {
        schema: Some("public".into()),
        tables: BTreeMap::from([
            (
                "part_child".into(),
                SnapshotTable {
                    partition_of: Some("public.parents".into()),
                    ..Default::default()
                },
            ),
            (
                "part_grandchild".into(),
                SnapshotTable {
                    partition_of: Some("part_child".into()),
                    ..Default::default()
                },
            ),
            (
                "inh_child".into(),
                SnapshotTable {
                    inherited_from: vec!["public.parents".into(), "kept_parent".into()],
                    ..Default::default()
                },
            ),
            (
                "fk_child".into(),
                SnapshotTable {
                    primary_key: Some(SnapshotPrimaryKey {
                        columns: vec!["id".into()],
                    }),
                    indexes: BTreeMap::from([
                        (
                            "fk_child_pkey".into(),
                            SnapshotIndex {
                                unique: true,
                                primary: true,
                                keys: vec![SnapshotIndexKey {
                                    column: Some("id".into()),
                                    expression: "id".into(),
                                    ..Default::default()
                                }],
                                include_columns: vec!["dropped".into()],
                                ..Default::default()
                            },
                        ),
                        (
                            "fk_child_ok_idx".into(),
                            SnapshotIndex {
                                unique: false,
                                primary: false,
                                keys: vec![SnapshotIndexKey {
                                    column: Some("ok_id".into()),
                                    expression: "ok_id".into(),
                                    ..Default::default()
                                }],
                                include_columns: vec!["dropped".into()],
                                ..Default::default()
                            },
                        ),
                    ]),
                    foreign_keys: BTreeMap::from([
                        (
                            "fk_parent".into(),
                            SnapshotForeignKey {
                                columns: vec!["parent_id".into()],
                                referenced_table: "public.parents".into(),
                                referenced_columns: vec!["id".into()],
                                ..Default::default()
                            },
                        ),
                        (
                            "fk_leaf".into(),
                            SnapshotForeignKey {
                                columns: vec!["leaf_id".into()],
                                referenced_table: "part_child".into(),
                                referenced_columns: vec!["id".into()],
                                ..Default::default()
                            },
                        ),
                        (
                            "fk_col".into(),
                            SnapshotForeignKey {
                                columns: vec!["target_code".into()],
                                referenced_table: "public.col_target".into(),
                                referenced_columns: vec!["code".into()],
                                ..Default::default()
                            },
                        ),
                        (
                            "fk_ok".into(),
                            SnapshotForeignKey {
                                columns: vec!["ok_id".into()],
                                referenced_table: "public.col_target".into(),
                                referenced_columns: vec!["id".into()],
                                ..Default::default()
                            },
                        ),
                    ]),
                    ..Default::default()
                },
            ),
        ]),
        ..Default::default()
    };

    let mut skipped_objects = SkippedObjects::default();
    skipped_objects.record(
        "parents",
        &[CatalogConflict {
            object: "table:public.parents".into(),
            relation: "public.parents".into(),
            category: None,
            migration: SchemaProvenance::new("01.sql", 1),
            field: "comment",
            migration_value: serde_json::json!("a"),
            catalog_value: serde_json::json!("b"),
        }],
    );
    skipped_objects.record(
        "col_target",
        &[CatalogConflict {
            object: "column:public.col_target.code".into(),
            relation: "public.col_target".into(),
            category: Some(SchemaCoverageCategory::Columns),
            migration: SchemaProvenance::new("01.sql", 2),
            field: "dataType",
            migration_value: serde_json::json!("text"),
            catalog_value: serde_json::json!("integer"),
        }],
    );
    skipped_objects.record(
        "fk_child",
        &[CatalogConflict {
            object: "column:public.fk_child.dropped".into(),
            relation: "public.fk_child".into(),
            category: Some(SchemaCoverageCategory::Columns),
            migration: SchemaProvenance::new("01.sql", 3),
            field: "dataType",
            migration_value: serde_json::json!("text"),
            catalog_value: serde_json::json!("integer"),
        }],
    );

    let result = skipped_objects.apply(&mut snapshot);
    assert!(!snapshot.tables.contains_key("part_child"));
    assert!(!snapshot.tables.contains_key("part_grandchild"));
    assert_eq!(
        snapshot.tables["inh_child"].inherited_from,
        vec!["kept_parent".to_string()]
    );
    assert_eq!(
        snapshot.tables["fk_child"]
            .primary_key
            .as_ref()
            .map(|pk| pk.columns.as_slice()),
        Some(&["id".to_string()][..])
    );
    assert_eq!(
        snapshot.tables["fk_child"]
            .indexes
            .keys()
            .cloned()
            .collect::<Vec<_>>(),
        vec!["fk_child_pkey".to_string()]
    );
    assert!(snapshot.tables["fk_child"].indexes["fk_child_pkey"]
        .include_columns
        .is_empty());
    assert_eq!(
        snapshot.tables["fk_child"]
            .foreign_keys
            .keys()
            .cloned()
            .collect::<Vec<_>>(),
        vec!["fk_ok".to_string()]
    );
    assert!(result.dropped_foreign_key("fk_child", "parent_id"));
    assert!(result.dropped_foreign_key("fk_child", "leaf_id"));
    assert!(result.dropped_foreign_key("fk_child", "target_code"));
    assert!(!result.dropped_foreign_key("fk_child", "ok_id"));
}

#[test]
fn apply_preserves_case_distinct_catalog_keys() {
    let mut snapshot = Snapshot {
        schema: Some("public".into()),
        tables: BTreeMap::from([
            ("Orders".into(), SnapshotTable::default()),
            ("orders".into(), SnapshotTable::default()),
            (
                "upper_leaf".into(),
                SnapshotTable {
                    partition_of: Some("public.\"Orders\"".into()),
                    ..Default::default()
                },
            ),
            (
                "lower_leaf".into(),
                SnapshotTable {
                    partition_of: Some("public.orders".into()),
                    ..Default::default()
                },
            ),
            (
                "links".into(),
                SnapshotTable {
                    inherited_from: vec!["public.Orders".into(), "orders".into()],
                    foreign_keys: BTreeMap::from([
                        (
                            "fk_upper".into(),
                            SnapshotForeignKey {
                                columns: vec!["upper_id".into()],
                                referenced_table: "public.Orders".into(),
                                referenced_columns: vec!["id".into()],
                                ..Default::default()
                            },
                        ),
                        (
                            "fk_lower".into(),
                            SnapshotForeignKey {
                                columns: vec!["lower_id".into()],
                                referenced_table: "orders".into(),
                                referenced_columns: vec!["id".into()],
                                ..Default::default()
                            },
                        ),
                    ]),
                    ..Default::default()
                },
            ),
        ]),
        ..Default::default()
    };

    let mut skipped_objects = SkippedObjects::default();
    skipped_objects.record(
        "Orders",
        &[CatalogConflict {
            object: "table:public.\"Orders\"".into(),
            relation: "public.\"Orders\"".into(),
            category: None,
            migration: SchemaProvenance::new("01.sql", 1),
            field: "comment",
            migration_value: serde_json::json!("a"),
            catalog_value: serde_json::json!("b"),
        }],
    );

    let result = skipped_objects.apply(&mut snapshot);
    assert!(!snapshot.tables.contains_key("Orders"));
    assert!(snapshot.tables.contains_key("orders"));
    assert!(!snapshot.tables.contains_key("upper_leaf"));
    assert!(snapshot.tables.contains_key("lower_leaf"));
    assert_eq!(
        snapshot.tables["links"].inherited_from,
        vec!["orders".to_string()]
    );
    assert_eq!(
        snapshot.tables["links"]
            .foreign_keys
            .keys()
            .cloned()
            .collect::<Vec<_>>(),
        vec!["fk_lower".to_string()]
    );
    assert!(result.dropped_foreign_key("links", "upper_id"));
    assert!(!result.dropped_foreign_key("links", "lower_id"));
}
