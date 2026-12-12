use super::replay_review_fixture;

#[path = "view_binding_follow_ups.rs"]
mod view_binding_follow_ups;

#[test]
fn final_review_conditional_table_rename_exposes_fallback_constraint_drop() {
    let state = replay_review_fixture("final-review-table-rename.sql");
    let readers = state.relation("public", "readers").unwrap();
    assert!(!readers.coverage.constraints.is_proven());
}

#[test]
fn final_review_conditional_index_creation_can_shadow_a_later_drop() {
    let state = replay_review_fixture("final-review-index-create.sql");
    let readers = state.relation("public", "readers").unwrap();
    assert!(!readers.indexes["readers_lookup"].proven);
}

#[test]
fn final_review_generated_index_name_can_redirect_a_later_drop() {
    let state = replay_review_fixture("final-review-index-generated.sql");
    eprintln!("{:?}", state.opaque_statements);
    let items = state.relation("public", "items").unwrap();
    assert!(!items.indexes["items_id_idx"].proven);
}

#[test]
fn final_review_index_drop_accounts_for_shared_guessed_and_explicit_names() {
    let state = replay_review_fixture("final-review-index-same-schema.sql");
    let zeta = state.relation("public", "zeta").unwrap();
    assert!(!zeta.indexes["alpha_id_idx"].proven);
}

#[test]
fn final_review_plain_column_addition_does_not_shadow_index_drop() {
    let state = replay_review_fixture("final-review-index-plain-column.sql");
    let readers = state.relation("public", "readers").unwrap();
    assert!(readers.coverage.indexes.is_proven());
    assert!(!readers.indexes.contains_key("readers_lookup"));
    let metadata = state.relation("staging", "metadata").unwrap();
    assert!(!metadata.coverage.columns.is_proven());
}

#[test]
fn final_review_conditional_not_null_keeps_constraint_guards_uncertain() {
    let state = replay_review_fixture("final-review-conditional-not-null.sql");
    for name in ["metadata", "required"] {
        let relation = state.relation("staging", name).unwrap();
        assert!(!relation.coverage.constraints.is_proven(), "{name}");
        assert!(relation.unique_constraints.is_empty(), "{name}");
    }
    let readers = state.relation("public", "readers").unwrap();
    assert!(!readers.indexes.contains_key("readers_extra"));
    assert!(!readers.indexes["lookup_key"].proven);
}

#[test]
fn final_review_index_rename_can_reach_a_fallback_primary_key() {
    let state = replay_review_fixture("final-review-index-rename.sql");
    let readers = state.relation("public", "readers").unwrap();
    assert!(!readers.coverage.constraints.is_proven());
}

#[test]
fn final_review_definite_view_drop_retires_only_the_source_gap() {
    let state = replay_review_fixture("final-review-view-drop.sql");
    let replacement = state.relation("public", "reader_view").unwrap();
    assert!(replacement.coverage.all_proven());
    assert!(replacement.view.is_none());
    let targets: Vec<_> = state
        .opaque_statements
        .iter()
        .filter_map(|gap| gap.target.as_ref().map(|(_, name)| name.as_str()))
        .collect();
    assert!(!targets.contains(&"reader_view"), "{targets:?}");
    assert!(targets.contains(&"former_reader_view"), "{targets:?}");
}

#[test]
fn final_review_guarded_primary_key_can_target_a_conditional_temp_table() {
    let state = replay_review_fixture("review-temp-alter.sql");
    let items = state.relation("public", "items").unwrap();
    assert!(items.primary_key.is_none(), "{:?}", items.primary_key);
    assert!(!items.coverage.constraints.is_proven());
    let cleaned = state.relation("public", "cleaned_items").unwrap();
    assert_eq!(
        cleaned.primary_key.as_ref().unwrap().name,
        "cleaned_items_pk"
    );
    assert!(cleaned.coverage.all_proven());
    let rolled_back = state.relation("public", "rolled_back_items").unwrap();
    assert!(rolled_back.primary_key.is_none());
    assert!(!rolled_back.coverage.constraints.is_proven());
}

#[test]
fn final_review_qualified_conditional_view_operations_keep_scoped_evidence() {
    use no_mistakes_postgres_sql::SchemaRelationKind;

    for fixture in [
        "review-conditional-view-create.sql",
        "review-conditional-view-drop.sql",
    ] {
        let state = replay_review_fixture(fixture);
        let view = ("public".to_owned(), "optional_view".to_owned());
        assert_eq!(
            state.omitted_relation_kind(&view),
            Some(SchemaRelationKind::View)
        );
        assert!(state
            .opaque_statements
            .iter()
            .all(|gap| gap.target.is_some()));
        assert!(state
            .relation("public", "readers")
            .unwrap()
            .coverage
            .all_proven());
    }
}

#[test]
fn final_review_unqualified_view_drop_keeps_later_binding_uncertain() {
    let state = replay_review_fixture("review-unqualified-view-drop.sql");
    for name in ["reader_view", "active_readers", "replacement_readers"] {
        let replacement = state.relation("public", name).unwrap();
        assert!(replacement.view.is_none());
        assert!(replacement.coverage.all_proven());
    }
    for name in ["active_readers", "replacement_readers"] {
        let later = state.relation("archive", name).unwrap();
        assert!(!later.view.as_ref().unwrap().has_proven_presence());
    }
}
