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

#[test]
fn unknown_type_search_path_withholds_values_and_column_bindings() {
    let loaded = load_sql_files(&fixture_dir("edge-cases"), &["review_enum_scope.sql"]);
    let state = SchemaState::from_named_files(&[(&loaded[0].0, &loaded[0].1)]);
    assert!(!state.enums[&("enum_review".into(), "status".into())].has_proven_values());
    assert!(state.enums[&("public".into(), "unchanged_status".into())].has_proven_values());
    let typed = state.relation("public", "typed_values").unwrap();
    assert!(!typed.coverage.columns.is_proven());
    assert!(typed.columns.iter().any(|col| col.name == "value"));
    let native = state.relation("public", "native_values").unwrap();
    assert_eq!(native.columns.len(), 1);
    assert_eq!(native.columns[0].name, "ordinary");
    assert!(native.columns[0].enum_type.is_none());
}

#[test]
fn untracked_cascades_cannot_certify_dependent_keys_and_checks() {
    let directory = fixture_dir("edge-cases");
    let loaded = load_sql_files(
        &directory,
        &["review_external_type.sql", "review_unresolved_function.sql"],
    );
    let typed = SchemaState::from_named_files(&[(&loaded[0].0, &loaded[0].1)]);
    let unknown_key = typed.relation("public", "external_type_key").unwrap();
    assert!(!unknown_key.coverage.indexes.is_proven());
    assert!(!unknown_key.coverage.constraints.is_proven());
    assert!(typed
        .relation("public", "unaffected_type_key")
        .unwrap()
        .coverage
        .all_proven());
    let routine = SchemaState::from_named_files(&[(&loaded[1].0, &loaded[1].1)]);
    let target = routine
        .relation("public", "external_function_target")
        .unwrap();
    assert!(!target.coverage.constraints.is_proven());
    assert!(!target.coverage.indexes.is_proven());
}

#[test]
fn routine_cascade_follows_proven_body_and_partition_dependencies() {
    let loaded = load_sql_files(&fixture_dir("edge-cases"), &["review_routine_cascades.sql"]);
    let state = SchemaState::from_named_files(&[(&loaded[0].0, &loaded[0].1)]);
    for name in ["routine_partitioned", "routine_partition"] {
        assert!(state.relation("public", name).is_none(), "{name}");
    }
    assert!(state
        .relation("public", "routine_ordinary")
        .unwrap()
        .coverage
        .all_proven());
    assert_eq!(
        state
            .functions
            .keys()
            .map(|key| key.name.as_str())
            .collect::<Vec<_>>(),
        ["review_text_body"]
    );
    let overload = state.relation("public", "external_overload").unwrap();
    assert_eq!(overload.check_constraints.len(), 1);
    assert!(!overload.coverage.constraints.is_proven());
}

#[test]
fn serial_copy_default_does_not_outlive_the_owned_sequence() {
    let loaded = load_sql_files(&fixture_dir("edge-cases"), &["review_copied_serial.sql"]);
    let state = SchemaState::from_named_files(&[(&loaded[0].0, &loaded[0].1)]);
    let copied = state.relation("public", "serial_copy").unwrap();
    assert!(copied.coverage.columns.is_proven());
    assert!(copied.columns[0].default_expression.is_none());
    let unrelated = state.relation("public", "serial_plain").unwrap();
    assert_eq!(
        unrelated.columns[0].default_expression.as_deref(),
        Some("10")
    );
}

#[test]
fn relation_cascade_reaches_bound_sql_bodies_and_their_dependent_defaults() {
    let loaded = load_sql_files(
        &fixture_dir("edge-cases"),
        &["routine_relation_cascades.sql"],
    );
    let state = SchemaState::from_named_files(&[(&loaded[0].0, &loaded[0].1)]);
    assert!(
        state.opaque_statements.is_empty(),
        "{:?}",
        state.opaque_statements
    );
    let schema = "routine_cascade";
    assert_eq!(
        state
            .functions
            .keys()
            .map(|key| key.name.as_str())
            .collect::<Vec<_>>(),
        ["quoted_id", "unqualified_id"]
    );
    let consumer = state.relation(schema, "consumer").unwrap();
    assert!(consumer.coverage.all_proven());
    assert_eq!(
        consumer
            .columns
            .iter()
            .map(|column| column.default_expression.as_deref())
            .collect::<Vec<_>>(),
        [None, None]
    );
    let uncertain = state.relation(schema, "uncertain_consumer").unwrap();
    assert!(!uncertain.coverage.columns.is_proven());
    assert!(uncertain.columns[0].default_expression.is_some());
    let quoted = state.relation(schema, "quoted_consumer").unwrap();
    assert!(quoted.coverage.all_proven());
    assert!(quoted.columns[0].default_expression.is_some());
}

#[test]
fn implicit_builtin_regclass_defaults_lose_coverage_only_for_the_dropped_target() {
    let loaded = load_sql_files(
        &fixture_dir("edge-cases"),
        &["implicit_relation_regclass.sql"],
    );
    let state = SchemaState::from_named_files(&[(&loaded[0].0, &loaded[0].1)]);
    assert!(
        state.opaque_statements.is_empty(),
        "{:?}",
        state.opaque_statements
    );
    let schema = "builtin_dependency";
    let defaults = state.relation(schema, "has_defaults").unwrap();
    assert!(!defaults.coverage.columns.is_proven());
    assert!(defaults.coverage.indexes.is_proven());
    for name in ["custom_default", "other_default"] {
        let unchanged = state.relation(schema, name).unwrap();
        assert!(unchanged.coverage.all_proven(), "{name}");
        assert!(unchanged.columns[0].default_expression.is_some());
    }
}

#[test]
fn a_proven_view_call_signature_does_not_bind_to_a_different_overload() {
    let loaded = load_sql_files(
        &fixture_dir("edge-cases"),
        &["view_function_cast_overloads.sql"],
    );
    let state = SchemaState::from_named_files(&[(&loaded[0].0, &loaded[0].1)]);
    let schema = "view_overload";
    assert!(state.relation(schema, "typed_tracked").is_none());
    let external = state.relation(schema, "typed_external").unwrap();
    assert!(!external.view.as_ref().unwrap().has_proven_definition());
    assert!(!external.coverage.indexes.is_proven());
}
