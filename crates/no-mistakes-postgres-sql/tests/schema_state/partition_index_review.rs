use super::{fixture_dir, load_sql_files, SchemaState};

fn replay(files: &[&str]) -> SchemaState {
    let loaded = load_sql_files(&fixture_dir("ddl-partition-index-review"), files);
    let refs: Vec<_> = loaded
        .iter()
        .map(|(file, facts)| (file.as_str(), facts))
        .collect();
    SchemaState::from_named_files(&refs)
}

#[test]
fn optional_drop_of_an_unproven_column_invalidates_its_keys() {
    let state = replay(&["3_optional_drop.sql"]);
    let derived = state.relation("public", "derived_columns").unwrap();
    assert!(!derived.coverage.columns.is_proven());
    assert!(!derived.coverage.constraints.is_proven());
    assert!(!derived.coverage.indexes.is_proven());
    let proven = state.relation("public", "proven_columns").unwrap();
    assert!(proven.coverage.all_proven());
    assert_eq!(proven.primary_key.as_ref().unwrap().columns, ["id"]);
    assert!(proven.indexes.contains_key("proven_columns_pkey"));
}

#[test]
fn reuses_an_incomplete_branch_without_creating_leaf_indexes() {
    let before = replay(&["1_unattached.sql"]);
    let schema = "partition_index_review";
    let root = before.relation(schema, "root_table").unwrap();
    let middle = before.relation(schema, "middle_table").unwrap();
    let leaf = before.relation(schema, "leaf_table").unwrap();
    assert!(!root.coverage.indexes.is_proven());
    assert!(!middle.coverage.indexes.is_proven());
    assert_eq!(
        middle.indexes["middle_preexisting"].partition_of,
        Some((schema.into(), "root_table".into(), "root_created".into()))
    );
    assert_eq!(leaf.indexes.len(), 1);
    assert_eq!(leaf.indexes["leaf_explicit"].partition_of, None);

    let after = replay(&["1_unattached.sql", "2_attach.sql"]);
    for table in ["root_table", "middle_table", "leaf_table"] {
        assert!(after
            .relation(schema, table)
            .unwrap()
            .coverage
            .indexes
            .is_proven());
    }
    let leaf = after.relation(schema, "leaf_table").unwrap();
    assert_eq!(
        leaf.indexes["leaf_explicit"].partition_of,
        Some((
            schema.into(),
            "middle_table".into(),
            "middle_preexisting".into()
        ))
    );
}

#[test]
fn leaves_operator_class_ambiguity_local_and_reuses_different_key_ordering() {
    let before = replay(&["4_existing_indexes.sql"]);
    let explicit = before.relation("public", "op_child").unwrap();
    assert!(!explicit.coverage.indexes.is_proven());
    assert!(explicit.coverage.constraints.is_proven());
    assert_eq!(explicit.indexes.len(), 1);
    assert_eq!(explicit.indexes["op_existing"].partition_of, None);

    let ordered = before.relation("public", "ordering_child").unwrap();
    assert!(ordered.coverage.all_proven());
    assert_eq!(ordered.indexes.len(), 1);
    let reused = &ordered.indexes["ordering_existing"];
    assert!(reused.keys[0].descending);
    assert_eq!(
        reused.partition_of,
        Some((
            "public".into(),
            "ordering_parent".into(),
            "ordering_root".into()
        ))
    );

    let after = replay(&["4_existing_indexes.sql", "5_drop_existing_indexes.sql"]);
    assert!(!after
        .relation("public", "op_child")
        .unwrap()
        .coverage
        .indexes
        .is_proven());
    let child = after.relation("public", "ordering_child").unwrap();
    assert!(child.coverage.indexes.is_proven());
    assert!(child.indexes.is_empty());
}

#[test]
fn table_attachment_builds_an_index_when_the_existing_branch_index_is_incomplete() {
    let state = replay(&["6_attach_table.sql"]);
    let schema = "partition_attach_review";
    let parent = state.relation(schema, "parent_table").unwrap();
    assert!(parent.coverage.indexes.is_proven());

    let branch = state.relation(schema, "branch_table").unwrap();
    assert_eq!(branch.indexes["branch_pending"].partition_of, None);
    assert!(!branch.coverage.indexes.is_proven());
    assert_eq!(
        branch.indexes["branch_table_id_idx"].partition_of,
        Some((schema.into(), "parent_table".into(), "parent_idx".into()))
    );
    let leaf = state.relation(schema, "leaf_table").unwrap();
    assert_eq!(
        leaf.indexes["leaf_table_id_idx"].partition_of,
        Some((
            schema.into(),
            "branch_table".into(),
            "branch_table_id_idx".into()
        ))
    );
}
