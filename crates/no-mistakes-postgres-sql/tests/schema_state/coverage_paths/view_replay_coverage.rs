use super::{fixture_dir, load_sql_files, SchemaState};
use no_mistakes_postgres_sql::SchemaView;

#[test]
fn wildcard_freezing_preserves_known_shapes_and_withholds_unresolved_shapes() {
    let state = replay("review_view_wildcard_boundaries.sql");
    for name in ["projection_qualified", "projection_table_arm"] {
        let view = view(&state, name);
        assert!(view.has_proven_definition(), "{name}");
        assert_eq!(
            view.definition,
            "SELECT id, marker FROM public.projection_source"
        );
    }
    for name in [
        "projection_multiple_sources",
        "projection_external_qualified",
        "projection_external_bare",
    ] {
        assert!(!view(&state, name).has_proven_definition(), "{name}");
    }
}

#[test]
fn view_output_aliases_preserve_sort_bindings_only_when_proven() {
    let state = replay("review_view_alias_sort.sql");
    for (name, definition) in [
        (
            "alias_ordinal",
            "SELECT id AS renamed FROM public.alias_sort_input ORDER BY 1",
        ),
        (
            "alias_later_output",
            "SELECT id AS renamed, marker FROM public.alias_sort_input ORDER BY marker",
        ),
        (
            "alias_complex_label",
            "SELECT id BETWEEN 0 AND 50 AS in_range, marker AS kept FROM public.alias_sort_input ORDER BY 2",
        ),
    ] {
        let view = view(&state, name);
        assert!(view.has_proven_definition(), "{name}");
        assert_eq!(view.definition, definition);
    }
    for name in ["alias_masks_input", "alias_duplicate_output"] {
        assert!(!view(&state, name).has_proven_definition(), "{name}");
    }
}

#[test]
fn skipped_regclass_view_replacement_cannot_delete_view_using_an_old_dependency() {
    let state = replay("review_view_regclass_replacement.sql");
    for name in ["replaceable_regclass_view", "replaceable_regclass_child"] {
        assert!(!view(&state, name).has_proven_definition(), "{name}");
    }
    assert!(state
        .relation("public", "original_regclass_target")
        .is_none());
    assert!(state
        .relation("public", "changed_regclass_target")
        .is_some());
}

#[test]
fn conditional_enum_drop_withholds_dependent_routines_and_view_chains() {
    let state = replay("review_conditional_enum_dependents.sql");
    assert!(state.functions.iter().any(|(key, routine)| {
        key.name == "conditional_enum_ref" && !routine.has_proven_identity()
    }));
    assert!(!view(&state, "conditional_enum_view").has_proven_definition());
    assert!(!view(&state, "conditional_enum_view_child").has_proven_definition());
    assert!(view(&state, "conditional_enum_unrelated").has_proven_definition());
}

#[test]
fn conditional_enum_drop_can_remove_views_with_inferred_enum_outputs() {
    let loaded = load_sql_files(
        &fixture_dir("edge-cases"),
        &[
            "review_enum_view_output.sql",
            "review_enum_view_output_drop.sql",
        ],
    );
    let files: Vec<_> = loaded
        .iter()
        .map(|(path, facts)| (path.as_str(), facts))
        .collect();
    let before = SchemaState::from_named_files(&files[..1]);
    let after = SchemaState::from_named_files(&files);
    assert!(before
        .relation("public", "enum_output")
        .unwrap()
        .coverage
        .columns
        .is_proven());
    for name in ["enum_output", "enum_output_child"] {
        assert!(view(&before, name).has_proven_definition(), "{name}");
        assert!(!view(&after, name).has_proven_presence(), "{name}");
    }
}

#[test]
fn renaming_an_untracked_view_withholds_relation_columns_without_synthesizing_a_view() {
    let state = replay("review_untracked_view_rename.sql");
    assert!(state.relation("public", "renamed_untracked_view").is_none());
    let observer = state.relation("public", "rename_observer").unwrap();
    assert!(!observer.coverage.columns.is_proven());
    assert!(!observer.coverage.indexes.is_proven());
    assert!(observer.coverage.constraints.is_proven());
}

fn replay(fixture: &str) -> SchemaState {
    let loaded = load_sql_files(&fixture_dir("edge-cases"), &[fixture]);
    SchemaState::from_named_files(&[(&loaded[0].0, &loaded[0].1)])
}

fn view<'a>(state: &'a SchemaState, name: &str) -> &'a SchemaView {
    state
        .relation("public", name)
        .unwrap_or_else(|| panic!("missing {name}"))
        .view
        .as_ref()
        .unwrap()
}

#[test]
fn cte_wildcards_freeze_in_source_order_before_later_ddl() {
    let state = replay("cte-wildcards.sql");
    let delivery = view(&state, "delivery");
    assert!(delivery.has_proven_definition(), "{}", delivery.definition);
    assert!(delivery
        .definition
        .contains("SELECT seq, sent FROM public.packets"));
    assert!(delivery
        .definition
        .contains("SELECT number, delivered FROM batch"));
    assert_eq!(
        state.relation("public", "delivery").unwrap().columns[0].data_type,
        "bigint"
    );
    assert!(view(&state, "renamed")
        .definition
        .contains("SELECT number, delivered FROM batch"));
    assert_eq!(
        view(&state, "ambiguous").definition_gap().as_deref(),
        Some("cannot prove ordered source columns for wildcard batch.*")
    );
}

#[test]
fn wildcard_gaps_identify_the_unavailable_projection() {
    let state = replay("cte-wildcards.sql");
    assert!(view(&state, "labeled")
        .definition
        .contains("SELECT number FROM batch"));
    for (name, item) in [
        ("recursive_batch", "batch.*"),
        ("combined_batch", "batch.*"),
        ("excess_names", "batch.*"),
        ("excess_aliases", "item.*"),
        ("joined_batch", "p.*"),
    ] {
        assert_eq!(
            view(&state, name).definition_gap(),
            Some(format!(
                "cannot prove ordered source columns for wildcard {item}"
            )),
            "{name}"
        );
    }
}
