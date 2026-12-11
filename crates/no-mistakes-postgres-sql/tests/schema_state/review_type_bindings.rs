use super::replay;

#[test]
fn ambiguous_domain_drops_withhold_views_for_each_reachable_binding() {
    let state = replay("review_domain_drop_bindings.sql");
    assert!(state.domains[&("c".into(), "quantity".into())]);
    for (name, proven) in [
        ("uses_bare_cast", false),
        ("uses_fallback_domain", false),
        ("uses_bounded_cast", true),
        ("uses_dropped_column", false),
        ("uses_dropped_view", false),
        ("uses_qualified_enum", true),
        ("uses_later_domain", true),
        ("uses_partition_leaf", false),
        ("uses_partition_parent", false),
        ("uses_surviving_column", true),
    ] {
        let view = state
            .relation("public", name)
            .unwrap()
            .view
            .as_ref()
            .unwrap();
        assert_eq!(view.has_proven_presence(), proven, "{name}");
    }
    let columns = &state.relations[&("public".into(), "quantity_columns".into())]
        .coverage
        .columns;
    assert!(!columns.is_proven());
}

#[test]
fn ambiguous_domain_drop_includes_a_reachable_role_schema() {
    let state = replay("review_domain_role_fallback.sql");
    for (name, proven) in [
        ("uses_role", false),
        ("uses_external_role", false),
        ("uses_external_role_array", false),
        ("uses_external_role_column", false),
        ("uses_shadowed_role", true),
        ("uses_unrelated_role_type", true),
    ] {
        let view = state
            .relation("public", name)
            .unwrap()
            .view
            .as_ref()
            .unwrap();
        assert_eq!(view.has_proven_presence(), proven, "{name}");
    }
    for (name, proven) in [
        ("uses_known_enum", true),
        ("uses_independent_domain", true),
        ("uses_derived_domain", false),
        ("uses_external_role_check", false),
        ("uses_replacement_domain", false),
    ] {
        let relation = state.relation("public", name).unwrap();
        assert_eq!(relation.coverage.constraints.is_proven(), proven, "{name}");
    }
    let routine = state
        .functions
        .iter()
        .find(|(key, _)| key.name == "read_external_role");
    assert!(!routine.unwrap().1.has_proven_definition());
}

#[test]
fn ambiguous_domain_drop_honors_an_external_fallback_before_a_proven_binding() {
    let state = replay("review_domain_external_fallback.sql");
    for (name, proven) in [("uses_external", false), ("uses_shadowed", true)] {
        let relation = state.relation("public", name).unwrap();
        assert_eq!(relation.coverage.constraints.is_proven(), proven, "{name}");
    }
    assert!(!state.domains.contains_key(&("b".into(), "quantity".into())));
}

#[test]
fn generated_arrays_can_shadow_later_domains_without_proving_a_dependency() {
    let state = replay("review_generated_array_shadow.sql");
    let ambiguous = state.relation("public", "uses_earlier_array").unwrap();
    assert_eq!(ambiguous.columns.len(), 2);
    assert!(!ambiguous.coverage.columns.is_proven());
    assert!(!state
        .relation("public", "uses_earlier_array_view")
        .unwrap()
        .view
        .as_ref()
        .unwrap()
        .has_proven_presence());

    for name in ["uses_qualified_domain", "uses_earlier_domain"] {
        assert_eq!(state.relation("public", name).unwrap().columns.len(), 1);
    }
}
