#[test]
fn domain_cascade_drops_a_column_even_if_the_base_type_is_unresolved() {
    let files = load_sql_files(
        &fixture_dir("edge-cases"),
        &["domain_external_base.sql", "domain_external_base_drop.sql"],
    );
    let base = &files[0].1;
    let before = SchemaState::from_named_files(&[("01.sql", base)]);
    let orders = before.relation("public", "orders").unwrap();
    assert!(orders.coverage.columns.is_proven());
    assert!(orders.columns[1].type_uncertainty.is_some());

    let after = SchemaState::from_named_files(&[("01.sql", base), ("02.sql", &files[1].1)]);
    let orders = after.relation("public", "orders").unwrap();
    assert!(orders.coverage.columns.is_proven());
    assert_eq!(orders.columns.len(), 1);
    assert_eq!(orders.columns[0].name, "id");
}

#[test]
fn domain_cascade_withholds_generated_array_alias_columns() {
    let state = replay("domain_generated_array_cascade.sql");
    for name in ["direct_aliases", "transitive_aliases", "shadowed_array"] {
        let relation = state.relation("public", name).unwrap();
        assert!(!relation.coverage.columns.is_proven(), "{name}");
        assert!(!relation.coverage.constraints.is_proven(), "{name}");
    }
    for name in ["independent", "builtin_array"] {
        assert!(
            state
                .relation("public", name)
                .unwrap()
                .coverage
                .all_proven(),
            "{name}"
        );
    }
}

#[test]
fn conditional_domain_cascade_withholds_bound_routines_without_removing_them() {
    let state = replay("domain_conditional_routine_cascade.sql");
    let routines: Vec<_> = state
        .functions
        .iter()
        .map(|(key, function)| (key.name.as_str(), function.has_proven_definition()))
        .collect();
    assert_eq!(
        routines,
        [
            ("call_make_quantity", false),
            ("keep_quantity", true),
            ("make_quantity", false),
            ("read_limited_quantity", false),
            ("read_quantity", false)
        ]
    );
}

#[test]
fn unknown_path_routine_drop_matches_only_the_explicit_builtin_overload() {
    let state = replay("builtin_routine_unknown_path.sql");
    let overloads = state
        .functions
        .iter()
        .map(|(key, routine)| {
            (
                key.argument_types[0].as_str(),
                routine.has_proven_identity(),
            )
        })
        .collect::<Vec<_>>();
    assert_eq!(overloads, [("public.text", true), ("text", false)]);
}

#[test]
fn conditional_enum_cascade_marks_predicate_only_and_dependent_views_uncertain() {
    let state = replay("enum_conditional_predicate_view_cascade.sql");
    for name in ["filtered_counts", "filtered_summary", "ordered_enum_view"] {
        let view = state
            .relation("public", name)
            .expect("view should stay present as uncertain")
            .view
            .as_ref()
            .unwrap();
        assert!(!view.has_proven_presence(), "{name}");
    }
    for name in [
        "unrelated_view",
        "unrelated_ordered_view",
        "unrelated_ordinal_only_view",
    ] {
        let unrelated = state
            .relation("public", name)
            .unwrap()
            .view
            .as_ref()
            .unwrap();
        assert!(unrelated.has_proven_presence(), "{name}");
    }
}

#[test]
fn computed_cte_columns_allow_outer_count_star_output_and_withhold_direct_select() {
    let state = replay("view_computed_cte_outputs.sql");
    let counts = state.relation("public", "flagged_counts").unwrap();
    assert!(counts.coverage.columns.is_proven());
    assert_eq!(counts.columns.len(), 1);
    assert_eq!(counts.columns[0].name, "active_count");
    assert_eq!(counts.columns[0].data_type, "bigint");

    let selected = state.relation("public", "selected_flag").unwrap();
    assert!(!selected.coverage.columns.is_proven());
}

#[test]
fn composite_order_by_withholds_direct_reads_and_avoids_false_cascade() {
    let state = replay("view_order_composite_field_cascade.sql");
    let view = state
        .relation("public", "composite_ordered")
        .expect("composite_ordered must survive unrelated DROP COLUMN status CASCADE")
        .view
        .as_ref()
        .unwrap();
    assert!(!view.has_proven_presence());
}
