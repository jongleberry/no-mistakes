use super::{fixture_dir, load_sql_files, SchemaState};

#[test]
fn partition_index_names_follow_expression_labels_and_the_index_namespace() {
    let loaded = load_sql_files(
        &fixture_dir("ddl-partition-index-naming"),
        &["01_index_labels.sql"],
    );
    let (file, facts) = &loaded[0];
    let state = SchemaState::from_named_files(&[(file, facts)]);
    let child = state.relation("public", "child").unwrap();
    assert!(child.coverage.all_proven());
    for (child_name, parent_name) in [
        ("child_array_idx", "ix_array"),
        ("child_case_idx", "ix_conditional"),
        ("child_expr_idx", "ix_arithmetic"),
        ("child_id_idx", "ix_cast_column"),
        ("child_id_idx1", "ix_conditional_col"),
        ("child_id_payload_key1", "unique_route"),
        ("child_int4_idx", "ix_cast_type"),
        ("child_lower_idx", "ix_function"),
        ("child_x_idx", "ix_plain"),
    ] {
        let index = child
            .indexes
            .get(child_name)
            .unwrap_or_else(|| panic!("missing {child_name}: {:?}", child.indexes.keys()));
        assert_eq!(
            index.partition_of,
            Some(("public".into(), "routes".into(), parent_name.into())),
            "{child_name}"
        );
    }
    assert_eq!(child.indexes.len(), 9);
}

#[test]
fn uninferable_index_name_withholds_index_coverage_from_cross_schema_partitions() {
    let loaded = load_sql_files(
        &fixture_dir("ddl-partition-index-naming"),
        &["02_cross_schema_unnamed_expression.sql"],
    );
    let (file, facts) = &loaded[0];
    let state = SchemaState::from_named_files(&[(file, facts)]);
    let child = state.relation("public", "c").unwrap();
    assert!(!child.coverage.indexes.is_proven());
}

#[test]
fn uninferable_only_index_keeps_existing_partition_index_coverage() {
    let loaded = load_sql_files(
        &fixture_dir("ddl-partition-index-naming"),
        &["03_only_unnamed_expression.sql"],
    );
    let (file, facts) = &loaded[0];
    let state = SchemaState::from_named_files(&[(file, facts)]);
    let child = state.relation("public", "c").unwrap();
    assert!(child.coverage.indexes.is_proven());
}
