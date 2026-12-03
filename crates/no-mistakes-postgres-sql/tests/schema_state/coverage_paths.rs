use super::{fixture_dir, load_sql_files};
use no_mistakes_postgres_sql::{SchemaCoverageCategory as Cat, SchemaState};

#[test]
fn unsupported_index_syntax_only_invalidates_index_coverage() {
    let loaded = load_sql_files(&fixture_dir("edge-cases"), &["unsupported_ddl_scopes.sql"]);
    let state = SchemaState::from_named_files(&[(&loaded[0].0, &loaded[0].1)]);
    let target = state.relation("public", "unsupported_ddl_target").unwrap();
    assert!(
        target.coverage.columns.is_proven(),
        "{:#?}",
        state.opaque_statements
    );
    assert!(target.coverage.constraints.is_proven());
    assert!(!target.coverage.indexes.is_proven());
    assert!(target.coverage.triggers.is_proven());
}

#[test]
fn conditional_ddl_poisoning_preserves_unrelated_relations() {
    let loaded = load_sql_files(&fixture_dir("edge-cases"), &["conditional_ddl_scopes.sql"]);
    let state = SchemaState::from_named_files(&[(&loaded[0].0, &loaded[0].1)]);
    let target = state.relation("public", "ddl_target").unwrap();
    let partitioned = state.relation("public", "ddl_partitioned").unwrap();
    let child = state.relation("public", "ddl_partition").unwrap();
    let observer = state.relation("public", "ddl_observer").unwrap();
    assert!(!target.coverage.columns.is_proven());
    assert!(!target.coverage.indexes.is_proven());
    assert!(!target.coverage.constraints.is_proven());
    assert!(!target.indexes.contains_key("ddl_renamed_value_idx"));
    assert!(target.indexes.contains_key("ddl_value_idx"));
    assert!(target.comment.is_none());
    assert!(!partitioned.coverage.indexes.is_proven());
    assert!(!child.coverage.indexes.is_proven());
    assert!(
        observer.coverage.columns.is_proven(),
        "{:#?}",
        state.opaque_statements
    );
    assert!(observer.coverage.constraints.is_proven());
    assert!(observer.coverage.indexes.is_proven());
    assert!(state
        .opaque_statements
        .iter()
        .any(|statement| { statement.line == 13 && statement.categories == [Cat::Columns] }));
}

#[test]
fn inherited_constraint_removals_preserve_local_and_unrelated_evidence() {
    let loaded = load_sql_files(
        &fixture_dir("edge-cases"),
        &["inherited_constraint_removals.sql"],
    );
    let state = SchemaState::from_named_files(&[(&loaded[0].0, &loaded[0].1)]);
    let shared = state.relation("public", "inheritance_shared").unwrap();
    let local = state.relation("public", "inheritance_local").unwrap();
    let leaf = state.relation("public", "inheritance_leaf").unwrap();
    assert!(shared.check_constraints.is_empty());
    assert_eq!(local.check_constraints["positive_id"].inheritance_count, 0);
    assert!(leaf.check_constraints.is_empty());
    assert_eq!(
        shared
            .columns
            .iter()
            .find(|c| c.name == "payload")
            .unwrap()
            .inheritance_count,
        1
    );
    for name in [
        "constraint_partition",
        "constraint_partition_mid",
        "constraint_partition_leaf",
    ] {
        let relation = state.relation("public", name).unwrap();
        assert!(relation.foreign_keys.is_empty(), "{name}");
        assert!(relation.primary_key.is_none(), "{name}");
        assert!(relation.indexes.is_empty(), "{name}");
        assert!(relation.coverage.constraints.is_proven(), "{name}");
    }
    let consumer = state
        .relation("public", "constraint_partition_consumer")
        .unwrap();
    assert!(consumer.foreign_keys.is_empty());
    let referenced = state.relation("public", "constraint_reference").unwrap();
    assert!(referenced.primary_key.is_some());
}

#[test]
fn column_cascade_uses_dependencies_after_rename() {
    let loaded = load_sql_files(
        &fixture_dir("edge-cases"),
        &["column_dependent_objects.sql"],
    );
    let state = SchemaState::from_named_files(&[(&loaded[0].0, &loaded[0].1)]);
    for name in ["column_source", "column_source_child"] {
        let relation = state.relation("public", name).unwrap();
        assert_eq!(
            relation
                .columns
                .iter()
                .map(|col| col.name.as_str())
                .collect::<Vec<_>>(),
            ["source_id", "code"]
        );
        assert_eq!(relation.indexes.len(), 2);
        assert!(relation.check_constraints.is_empty());
    }
    assert!(!state
        .sequences
        .contains_key(&("public".into(), "column_source_payload_seq".into())));
    let consumer = state.relation("public", "column_consumer").unwrap();
    assert_eq!(
        consumer.foreign_keys["column_consumer_lookup_fkey"].referenced_columns,
        ["source_id"]
    );
    assert!(!consumer.coverage.columns.is_proven());
    for name in [
        "uses_payload",
        "uses_all_columns",
        "uses_payload_indirectly",
    ] {
        assert!(state.relation("public", name).is_none(), "{name}");
    }
    let independent = state.relation("public", "uses_only_id").unwrap();
    assert!(independent.coverage.indexes.is_proven());
    let ambiguous = state.relation("public", "ambiguous_column_use").unwrap();
    assert!(!ambiguous.coverage.indexes.is_proven());
}

#[test]
fn enum_drop_cascades_to_bound_casts() {
    let loaded = load_sql_files(&fixture_dir("edge-cases"), &["enum_cast_dependencies.sql"]);
    let state = SchemaState::from_named_files(&[(&loaded[0].0, &loaded[0].1)]);
    assert!(state.relation("public", "enum_cast_view").is_none());
    assert!(state.relation("public", "enum_cast_downstream").is_none());
    assert!(state.relation("public", "enum_cast_other").is_some());
    let defaults = state.relation("public", "enum_cast_defaults").unwrap();
    assert!(defaults.coverage.columns.is_proven());
    assert!(defaults.columns[0].default_expression.is_none());
    assert!(defaults.columns[1].default_expression.is_some());
    assert_eq!(defaults.columns[2].default_expression.as_deref(), Some("8"));
    let bare = state.relation("public", "enum_bare_dependency").unwrap();
    assert!(!bare.coverage.columns.is_proven());
}

#[test]
fn dropping_partitioned_unique_index_cascades_leaf_foreign_keys() {
    let loaded = load_sql_files(
        &fixture_dir("edge-cases"),
        &["drop_attached_unique_index.sql"],
    );
    let state = SchemaState::from_named_files(&[(&loaded[0].0, &loaded[0].1)]);
    let leaf = state.relation("public", "drop_index_leaf").unwrap();
    assert!(leaf.indexes.is_empty());
    let reference = state.relation("public", "drop_index_refs_leaf").unwrap();
    assert!(reference.coverage.constraints.is_proven());
    assert!(reference.foreign_keys.is_empty());
    let unrelated = state
        .relation("public", "drop_index_refs_unrelated")
        .unwrap();
    assert!(unrelated.coverage.constraints.is_proven());
    assert_eq!(unrelated.foreign_keys.len(), 1);
}
