use super::{fixture_dir, load_sql_files, SchemaState};
use no_mistakes_postgres_sql::SchemaCoverageCategory as Cat;

fn replay(files: &[&str]) -> SchemaState {
    let loaded = load_sql_files(&fixture_dir("ddl-index-naming-matrix"), files);
    let named: Vec<_> = loaded
        .iter()
        .map(|(file, facts)| (file.as_str(), facts))
        .collect();
    SchemaState::from_named_files(&named)
}

#[test]
fn copied_indexes_name_parenthesized_collated_and_cast_expressions() {
    let state = replay(&["01_expression_names.sql"]);
    let partition = state.relation("naming", "branch").unwrap();
    assert!(partition.coverage.indexes.is_proven());
    assert_eq!(partition.indexes.len(), 7);
    for (child, parent) in [
        ("branch_case_idx", "indexed_case_without_else"),
        ("branch_id_idx", "indexed_qualified_column"),
        ("branch_int8_idx", "indexed_array_cast"),
        ("branch_int8_idx1", "indexed_catalog_cast"),
        ("branch_numeric_idx", "indexed_unaliased_cast"),
        ("branch_payload_idx", "indexed_collation"),
        ("branch_row_idx", "indexed_named_cast"),
    ] {
        assert_eq!(
            partition
                .indexes
                .get(child)
                .unwrap_or_else(|| panic!("missing {child}: {:?}", partition.indexes.keys()))
                .partition_of,
            Some(("naming".into(), "root".into(), parent.into())),
            "{child}"
        );
    }
}

#[test]
fn table_attachment_reuses_a_parenthesized_index_expression() {
    let state = replay(&["02_expression_attachment.sql"]);
    let child = state.relation("public", "expr_child").unwrap();
    assert!(child.coverage.all_proven());
    assert_eq!(child.indexes.len(), 1);
    assert_eq!(
        child.indexes["equivalent_child_idx"].partition_of,
        Some((
            "public".into(),
            "expr_root".into(),
            "expr_parent_idx".into()
        ))
    );
}

#[test]
fn index_attachment_can_resolve_qualified_names_with_an_unknown_search_path() {
    const SETUP: &str = "03_scoped_attachment_setup.sql";
    let unresolved = replay(&[SETUP, "04_search_path_attachment.sql"]);
    let child = unresolved.relation("path_scope", "child").unwrap();
    assert!(!child.coverage.indexes.is_proven());
    assert!(child.coverage.partitions.is_proven());
    assert_eq!(child.indexes["scoped_child_idx"].partition_of, None);
    assert!(unresolved.opaque_statements.iter().any(|record| {
        record.file == "04_search_path_attachment.sql" && record.categories == [Cat::Indexes]
    }));

    let qualified = replay(&[SETUP, "05_qualified_attachment.sql"]);
    assert!(qualified.opaque_statements.is_empty());
    let child = qualified.relation("path_scope", "child").unwrap();
    assert!(child.coverage.all_proven());
    assert_eq!(
        child.indexes["scoped_child_idx"].partition_of,
        Some((
            "path_scope".into(),
            "parent".into(),
            "scoped_parent_idx".into()
        ))
    );
}
