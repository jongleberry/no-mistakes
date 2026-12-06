use super::{fixture_dir, load_sql_files, SchemaState};
use no_mistakes_postgres_sql::SchemaCoverageCategory as Cat;

fn replay(files: &[&str]) -> SchemaState {
    let loaded = load_sql_files(&fixture_dir("ddl-attachment-evidence"), files);
    let refs: Vec<_> = loaded
        .iter()
        .map(|(file, facts)| (file.as_str(), facts))
        .collect();
    SchemaState::from_named_files(&refs)
}

#[test]
fn distinguishes_partial_conditional_and_repeated_index_attachments() {
    let state = replay(&["1_index_targets.sql", "3_attach_known_parents.sql"]);
    let opaque: Vec<_> = state
        .opaque_statements
        .iter()
        .map(|statement| {
            assert_eq!(statement.categories, [Cat::Indexes]);
            statement.target.as_ref().unwrap().1.as_str()
        })
        .collect();
    assert_eq!(opaque, ["missing_child_parent", "conditional_parent"]);

    let repeated = state.relation("public", "repeated_child").unwrap();
    assert!(repeated.coverage.all_proven());
    assert_eq!(
        repeated.indexes["repeated_child_idx"].partition_of,
        Some((
            "public".into(),
            "repeated_parent".into(),
            "repeated_parent_idx".into()
        ))
    );
    assert_eq!(repeated.indexes["unrelated_child_idx"].partition_of, None);
    let conditional = state.relation("public", "conditional_child").unwrap();
    assert!(!conditional.coverage.indexes.is_proven());
    assert_eq!(
        conditional.indexes["conditional_child_idx"].partition_of,
        None
    );
}

#[test]
fn records_unknown_target_when_the_parent_index_is_outside_the_analyzed_files() {
    let state = replay(&["1_index_targets.sql", "4_attach_external_parent.sql"]);
    assert_eq!(state.opaque_statements.len(), 1);
    assert_eq!(state.opaque_statements[0].target, None);
    assert_eq!(state.opaque_statements[0].categories, [Cat::Indexes]);
    let candidate = state.relation("public", "missing_parent_child").unwrap();
    assert!(!candidate.coverage.indexes.is_proven());
    assert!(candidate.coverage.partitions.is_proven());
    assert_eq!(
        candidate.indexes["missing_parent_child_idx"].partition_of,
        None
    );
}

#[test]
fn withholds_index_attachments_through_an_ambiguous_branch() {
    let state = replay(&["5_attach_branch_with_ambiguous_index.sql"]);
    for (table, index) in [
        ("attach_branch", "attach_candidate"),
        ("propagate_branch", "propagate_candidate"),
    ] {
        let branch = state.relation("public", table).unwrap();
        assert!(!branch.coverage.indexes.is_proven());
        assert!(branch.coverage.constraints.is_proven());
        assert_eq!(branch.indexes.len(), 1);
        assert_eq!(branch.indexes[index].partition_of, None);
    }
    for table in ["attach_leaf", "propagate_leaf"] {
        let leaf = state.relation("public", table).unwrap();
        assert!(!leaf.coverage.indexes.is_proven());
        assert!(leaf.coverage.constraints.is_proven());
        assert_eq!(leaf.indexes.len(), 1);
    }
    assert!(state
        .relation("public", "unaffected_indexes")
        .unwrap()
        .coverage
        .all_proven());
}

#[test]
fn adds_only_local_columns_and_tracks_new_serial_ownership() {
    let state = replay(&["6_alter_columns.sql", "8_add_external_foreign_key.sql"]);
    let parent = state.relation("public", "column_parent").unwrap();
    assert_eq!(parent.columns.len(), 1);
    assert_eq!(parent.columns[0].default_expression, None);
    let child = state.relation("public", "column_child").unwrap();
    assert_eq!(child.columns[1].name, "local_only");
    assert!(child.columns[1].local);
    assert_eq!(child.columns[1].inheritance_count, 0);
    assert!(!state
        .sequences
        .contains_key(&("public".into(), "column_parent_id_seq".into())));
    let sequence = &state.sequences[&("public".into(), "serial_owner_generated_id_seq".into())];
    assert_eq!(
        sequence.owned_by,
        Some((
            "public".into(),
            "serial_owner".into(),
            "generated_id".into()
        ))
    );
    let owner = state.relation("public", "serial_owner").unwrap();
    assert_eq!(owner.columns[1].name, "generated_id");
    assert!(!owner.columns[1].nullable);

    let referencing = state.relation("public", "referencing_table").unwrap();
    assert!(!referencing.coverage.constraints.is_proven());
    assert!(referencing.coverage.columns.is_proven());
    assert!(referencing.foreign_keys.is_empty());
}
