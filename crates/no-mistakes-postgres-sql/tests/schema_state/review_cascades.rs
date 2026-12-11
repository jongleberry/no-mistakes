use super::{fixture_dir, load_sql_files};
use no_mistakes_postgres_sql::SchemaState;

fn replay(file: &str) -> SchemaState {
    let loaded = load_sql_files(&fixture_dir("edge-cases"), &[file]);
    SchemaState::from_named_files(&[(&loaded[0].0, &loaded[0].1)])
}

#[test]
fn a_view_cast_depends_on_a_domain_with_an_unresolved_base() {
    let state = replay("view_cast_external_domain.sql");
    assert!(state.relation("public", "uses_domain").is_none());
    assert!(state.relation("public", "uses_enum").is_some());
}

#[test]
fn dropping_enum_partition_keys_removes_the_partition_tree() {
    let state = replay("review_cascade_partition_types.sql");
    assert!(state.relation("public", "mood_parent").is_none());
    assert!(state.relation("public", "mood_leaf").is_none());
    let ordinary = state.relation("public", "other_moods").unwrap();
    assert_eq!(ordinary.columns[0].name, "id");
}

#[test]
fn column_cascades_withhold_only_expressions_using_removed_objects() {
    let state = replay("review_cascade_owned_column.sql");
    let sequence = state.relation("public", "uses_sequence").unwrap();
    assert!(!sequence.coverage.columns.is_proven());
    assert!(!sequence.coverage.constraints.is_proven());
    let array = state.relation("public", "uses_row_type").unwrap();
    assert!(!array.coverage.columns.is_proven());
    let unrelated = state.relation("public", "safe_default").unwrap();
    assert!(unrelated.coverage.all_proven());
    assert_eq!(
        unrelated.columns[0].default_expression.as_deref(),
        Some("1")
    );
}

#[test]
fn a_conditional_recursive_alter_withholds_inherited_column_evidence() {
    let state = replay("review_conditional_inherited_alter.sql");
    for name in ["conditional_parent", "conditional_child"] {
        assert!(!state
            .relation("public", name)
            .unwrap()
            .coverage
            .columns
            .is_proven());
    }
    assert!(state
        .relation("public", "unrelated_alter")
        .unwrap()
        .coverage
        .all_proven());
}

#[test]
fn an_expression_alias_does_not_prove_a_new_partition_index() {
    let state = replay("review_partition_expression_aliases.sql");
    let leaf = state.relation("public", "expression_leaf").unwrap();
    assert_eq!(leaf.indexes.len(), 1);
    assert!(leaf.indexes.contains_key("leaf_expression_idx"));
    assert!(!leaf.coverage.indexes.is_proven());

    let normalized = state.relation("public", "normalized_leaf").unwrap();
    assert!(normalized.coverage.indexes.is_proven());
    assert_eq!(normalized.indexes.len(), 1);
    assert_eq!(
        normalized.indexes["normalized_leaf_idx"]
            .partition_of
            .as_ref()
            .unwrap()
            .2,
        "normalized_tree_idx"
    );
}

#[test]
fn foreign_key_reuse_requires_the_same_initial_deferral_timing() {
    let state = replay("review_partition_foreign_keys.sql");
    let leaf = state.relation("public", "timing_leaf").unwrap();
    assert!(leaf.coverage.constraints.is_proven());
    assert_eq!(leaf.foreign_keys.len(), 1);
    let local = &leaf.foreign_keys["local_fk"];
    assert!(local.deferrable);
    assert!(!local.initially_deferred);
    assert!(local.partition_of.is_none());
    for name in ["unresolved_targets", "unresolved_leaf"] {
        assert!(!state
            .relation("public", name)
            .unwrap()
            .coverage
            .constraints
            .is_proven());
    }
}

#[test]
fn routine_cascades_account_for_row_types_and_dml_bindings() {
    use no_mistakes_postgres_sql::schema_state::{SqlSchemaAuxiliaryEvent, SqlSchemaEventKind};

    let loaded = load_sql_files(
        &fixture_dir("edge-cases"),
        &["review_routine_signature_relations.sql"],
    );
    let routines: std::collections::BTreeSet<_> = loaded[0]
        .1
        .schema_events
        .iter()
        .filter_map(|event| {
            let SqlSchemaEventKind::Auxiliary(event) = &event.kind else {
                return None;
            };
            let SqlSchemaAuxiliaryEvent::CreateFunction(routine) = event.as_ref() else {
                return None;
            };
            Some(routine.target.name.name.as_str())
        })
        .collect();
    let removed = [
        "pos_call",
        "temporal_alias",
        "row_argument",
        "uses_insert_target",
    ];
    for name in removed.into_iter().chain(["uses_dml_column"]) {
        assert!(routines.contains(name), "{name} did not parse");
    }
    let state = SchemaState::from_named_files(&[(&loaded[0].0, &loaded[0].1)]);
    for name in removed {
        assert!(state.functions.keys().all(|key| key.name != name), "{name}");
    }
    let (_, retained) = state
        .functions
        .iter()
        .find(|(key, _)| key.name == "uses_dml_column")
        .unwrap();
    assert!(!retained.has_proven_identity());
}

#[test]
fn copied_and_renamed_indexes_use_the_current_relation_columns() {
    let state = replay("review_index_owner_expressions.sql");
    for table in ["copied_index_owner", "renamed_index_owner"] {
        let relation = state.relation("public", table).unwrap();
        let index = relation.indexes.values().next().unwrap();
        assert!(index.definition.contains(&format!("ON public.{table}")));
        assert!(!index.definition.contains("old_index_owner."));
        assert_eq!(index.predicate.as_deref(), Some("id > 0"));
    }
}

#[test]
fn generated_enum_array_names_cannot_leave_proven_view_definitions() {
    let state = replay("review_generated_enum_array.sql");
    assert!(state.relation("public", "ordinary_array_type").is_none());
    let unresolved = state.relation("public", "explicit_array_type").unwrap();
    assert!(!unresolved.view.as_ref().unwrap().has_proven_definition());
}

#[test]
fn domain_cascade_withholds_views_using_generated_array_aliases() {
    let state = replay("domain_generated_array_view_cascade.sql");
    let proven = |schema| {
        state
            .relation(schema, "quantities")
            .unwrap()
            .view
            .as_ref()
            .unwrap()
            .has_proven_definition()
    };
    assert!(!proven("public"));
    assert!(proven("audit"));
}

include!("review_cascades_domain_cascades.rs");

include!("review_cascades_view_moves.rs");
