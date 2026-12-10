use super::replay_review_fixture;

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
