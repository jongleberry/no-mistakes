use super::{fixture_dir, load_sql_files, SchemaState};

#[test]
fn preserves_partition_index_creation_order_and_null_uniqueness() {
    let loaded = load_sql_files(
        &fixture_dir("ddl-index-lineage"),
        &["1_partition_key_indexes.sql"],
    );
    let replay = SchemaState::from_named_files(&[(loaded[0].0.as_str(), &loaded[0].1)]);
    assert!(
        replay.opaque_statements.is_empty(),
        "{:#?}",
        replay.opaque_statements
    );
    for (table, name, source_table, source_index) in [
        (
            "naming_child",
            "naming_child_id_idx1",
            "naming_parent",
            "a_second",
        ),
        (
            "naming_leaf",
            "naming_leaf_id_idx1",
            "naming_child",
            "naming_child_id_idx1",
        ),
    ] {
        let partition = replay.relation("public", table).unwrap();
        assert!(partition.coverage.indexes.is_proven());
        assert_eq!(partition.indexes.len(), 1);
        assert_eq!(
            partition.indexes[name].partition_of,
            Some(("public".into(), source_table.into(), source_index.into()))
        );
    }
    let reuse = replay.relation("public", "reuse_child").unwrap();
    assert!(reuse.coverage.indexes.is_proven());
    assert_eq!(
        reuse.indexes["z_child_first"].partition_of,
        Some((
            "public".into(),
            "reuse_parent".into(),
            "reuse_parent_idx".into()
        ))
    );
    assert_eq!(reuse.indexes["a_child_second"].partition_of, None);

    let parent = replay.relation("public", "nullable_parent").unwrap();
    let child = replay.relation("public", "nullable_child").unwrap();
    assert!(child.coverage.indexes.is_proven());
    assert_eq!(child.unique_constraints.len(), 2);
    let local = &child.indexes["nullable_child_id_code_key"];
    assert_eq!(local.partition_of, None);
    assert!(!local.definition.contains("NULLS NOT DISTINCT"));
    let inherited = &child.indexes["nullable_child_id_code_key1"];
    assert_eq!(
        inherited.partition_of,
        Some((
            "public".into(),
            "nullable_parent".into(),
            "nullable_root_key".into()
        ))
    );
    assert!(inherited.definition.contains("NULLS NOT DISTINCT"));
    assert!(parent.indexes["nullable_root_key"]
        .definition
        .contains("NULLS NOT DISTINCT"));
}
