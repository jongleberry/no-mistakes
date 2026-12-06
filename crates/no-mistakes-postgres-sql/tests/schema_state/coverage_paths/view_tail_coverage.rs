use super::{fixture_dir, load_sql_files, SchemaState};

#[test]
fn views_keep_scoped_bindings_and_withhold_external_type_and_regclass_evidence() {
    let state = replay("review_view_tail_bindings.sql");
    let mixed = state
        .relation("public", "view_tail_mixed_binding")
        .unwrap()
        .view
        .as_ref()
        .unwrap();
    assert!(mixed.has_proven_definition());
    assert!(mixed
        .definition
        .contains("FROM public.view_tail_local AS local"));
    assert!(mixed.definition.contains("JOIN public.view_tail_qualified"));
    for name in [
        "view_tail_table_sort",
        "view_tail_numeric_regclass",
        "view_tail_underscore_type",
    ] {
        let view = state
            .relation("public", name)
            .unwrap()
            .view
            .as_ref()
            .unwrap();
        assert!(!view.has_proven_definition(), "{name}");
    }
    assert!(state
        .relation("public", "view_tail_externally_commented")
        .is_none());
    let transitioned = state
        .relation("public", "coverage_relation_kind_transition")
        .unwrap();
    assert!(!transitioned.coverage.columns.is_proven());
    assert_eq!(transitioned.comment, None);
}

#[test]
fn catalog_qualified_wildcards_and_regclass_literals_are_conservatively_withheld() {
    let state = replay("review_view_tail_three_part.sql");
    for (name, proven) in [
        ("tail_three_part_wildcard", false),
        ("tail_three_part_regclass", false),
        ("tail_two_part_wildcard", true),
    ] {
        let view = state
            .relation("public", name)
            .unwrap()
            .view
            .as_ref()
            .unwrap();
        assert_eq!(view.has_proven_definition(), proven, "{name}");
    }
}

#[test]
fn dropping_an_enum_walks_nested_partition_roots_and_leaves_unknown_label_order() {
    let state = replay("review_view_tail_enum_partitions.sql");
    for name in [
        "view_tail_partition_0",
        "view_tail_partition_1",
        "view_tail_partition_2",
        "view_tail_enum_materialized",
    ] {
        assert!(state.relation("public", name).is_none(), "{name}");
    }
    let enumeration = &state.enums[&("public".into(), "view_tail_ordered_enum".into())];
    assert!(!enumeration.has_proven_values());
    assert_eq!(enumeration.values, ["start", "end"]);
}

#[test]
fn a_partition_cascade_can_remove_a_routine_before_a_candidate_call_is_processed() {
    let state = replay("review_view_tail_routine_cascade.sql");
    assert!(state
        .relation("public", "view_tail_function_partition")
        .is_none());
    assert_eq!(
        state
            .functions
            .keys()
            .map(|key| key.name.as_str())
            .collect::<Vec<_>>(),
        ["view_tail_unrelated"],
    );
}

fn replay(fixture: &str) -> SchemaState {
    let loaded = load_sql_files(&fixture_dir("edge-cases"), &[fixture]);
    SchemaState::from_named_files(&[(&loaded[0].0, &loaded[0].1)])
}
