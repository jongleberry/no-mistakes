#[test]
fn nested_expression_cascades_withhold_only_unresolved_dependencies() {
    let state = replay("review_nested_expression_cascades.sql");
    assert!(state.relation("public", "removed_view").is_none());
    let default = state.relation("public", "view_default").unwrap();
    assert!(!default.coverage.columns.is_proven());

    let old = state.relation("public", "old_index_scope").unwrap();
    let new = state.relation("public", "new_index_scope").unwrap();
    assert!(old.indexes.contains_key("old_bound_idx"));
    assert!(!old.coverage.indexes.is_proven());
    assert!(new.indexes.is_empty());

    let policy = state.relation("public", "policy_outer").unwrap();
    assert!(policy.policies.contains_key("scoped_filter"));
    assert!(!policy.coverage.rls.is_proven());

    for table in ["maybe_removed_parent", "maybe_removed_leaf"] {
        let relation = state.relation("public", table).unwrap();
        assert!(!relation.coverage.columns.is_proven(), "{table}");
        assert!(!relation.coverage.indexes.is_proven(), "{table}");
    }
}

#[test]
fn an_untracked_type_cascade_withholds_views_and_their_dependents() {
    let state = replay("review_untracked_view_type.sql");
    for name in [
        "external_type_view",
        "external_type_dependent",
        "unrelated_type_view",
    ] {
        let view = state
            .relation("public", name)
            .unwrap()
            .view
            .as_ref()
            .unwrap();
        assert_eq!(view.has_proven_definition(), name == "unrelated_type_view");
    }
}

#[test]
fn domain_drop_cascade_preserves_unrelated_relation_and_domain_facts() {
    let state = replay("domain_drop_cascade_scope.sql");
    let orders = state.relation("public", "orders").unwrap();
    assert!(orders.coverage.all_proven());
    assert_eq!(orders.columns.len(), 1);
    assert_eq!(orders.columns[0].name, "id");
    let new_orders = state.relation("public", "new_orders").unwrap();
    assert!(new_orders.columns[0].type_uncertainty.is_none());
    assert_eq!(state.functions.len(), 1);
    let (key, function) = state.functions.iter().next().unwrap();
    assert_eq!(key.name, "read_order");
    assert!(function.has_proven_definition());
}

#[test]
fn domain_drop_cascade_withholds_only_routines_with_matching_array_candidates() {
    let state = replay("domain_generated_array_routine_cascade.sql");
    let routines: Vec<_> = state
        .functions
        .iter()
        .map(|(key, function)| (key.name.as_str(), function.has_proven_definition()))
        .collect();
    assert_eq!(
        routines,
        [("read_alias", false), ("read_audit_alias", true)]
    );
}

#[test]
fn domain_drop_cascade_withholds_dependents_of_possible_generated_array_bases() {
    let state = replay("domain_generated_array_base_cascade.sql");
    for table in [
        "orders",
        "checked_orders",
        "grouped_orders",
        "generated_orders",
    ] {
        let relation = state.relation("public", table).unwrap();
        assert!(!relation.coverage.columns.is_proven(), "{table}");
        assert_eq!(relation.columns.len(), 2, "{table}");
    }
    let exact = state.relation("public", "exact_orders").unwrap();
    assert!(exact.coverage.all_proven());
    assert_eq!(exact.columns.len(), 1);
    assert!(state
        .relation("audit", "orders")
        .unwrap()
        .coverage
        .all_proven());
    let routine = state.functions.values().next().unwrap();
    assert!(!routine.has_proven_definition());
    let view = state
        .relation("public", "list_report")
        .unwrap()
        .view
        .as_ref()
        .unwrap();
    assert!(!view.has_proven_definition());
}

#[test]
fn bare_json_requires_a_known_search_path() {
    let state = replay("json_search_path.sql");
    let bare = state.relation("public", "bare_json");
    assert!(bare.is_none_or(|relation| !relation.coverage.columns.is_proven()));
    let qualified = state.relation("public", "qualified_json").unwrap();
    assert!(qualified.coverage.columns.is_proven());
    assert!(qualified.columns[0].type_uncertainty.is_none());
}

#[test]
fn conditional_domain_cascade_withholds_dependent_views() {
    let state = replay("domain_conditional_routine_cascade.sql");
    for (name, proven) in [
        ("quantity_view", false),
        ("quantity_copy", false),
        ("quantity_array", false),
        ("unrelated_view", true),
    ] {
        let view = state
            .relation("public", name)
            .unwrap()
            .view
            .as_ref()
            .unwrap();
        assert_eq!(view.has_proven_definition(), proven, "{name}");
        assert_eq!(view.has_proven_presence(), proven, "{name}");
    }
}

#[test]
fn conditional_domain_cascade_uses_the_views_declaration_path() {
    let state = replay("domain_view_declaration_path.sql");
    for (name, present) in [
        ("app_quantity", true),
        ("role_quantity", false),
        ("legacy_quantities", false),
    ] {
        let view = state
            .relation("public", name)
            .unwrap()
            .view
            .as_ref()
            .unwrap();
        assert_eq!(view.has_proven_presence(), present, "{name}");
    }
}

#[test]
fn conditional_domain_shadow_stops_at_the_first_proven_fallback() {
    let state = replay("domain_base_fallback_order.sql");
    for name in ["orders", "labels", "packages", "shipments"] {
        let table = state.relation("public", name).unwrap();
        assert!(table.coverage.columns.is_proven(), "{name}");
        assert_eq!(table.columns.len(), 2, "{name}");
    }
}
