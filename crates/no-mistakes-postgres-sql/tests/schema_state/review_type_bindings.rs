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

#[test]
fn proof_conditional_domain_shadows_enum() {
    let state = replay("proof_types.sql");
    assert_eq!(
        state.domains.get(&("app".into(), "mood".into())),
        Some(&false)
    );
    let column = &state.relation("public", "t").unwrap().columns[0];
    assert!(column.enum_type.is_none() && column.type_uncertainty.is_some());
}

#[test]
fn proof_reused_domain_does_not_own_existing_cast() {
    let state = replay("proof_types.sql");
    assert_eq!(
        state
            .relation("public", "generated_values")
            .unwrap()
            .columns
            .len(),
        2
    );
}

#[test]
fn proof_ambiguous_drop_withholds_nullability() {
    let state = replay("proof_keys.sql");
    assert!(!state
        .relation("archive", "jobs")
        .unwrap()
        .coverage
        .columns
        .is_proven());
}

#[test]
fn proof_renaming_does_not_create_a_backing_index() {
    let state = replay("proof_keys.sql");
    let child = state.relation("archive", "tasks_child").unwrap();
    assert!(!child.coverage.indexes.is_proven());
    assert!(!child.coverage.constraints.is_proven());
}

#[test]
fn proof_attached_indexes_follow_possible_drop() {
    let state = replay("proof_indexes.sql");
    let child = state.relation("app", "child").unwrap();
    assert!(child.indexes["independent"].proven);
    assert_eq!(child.indexes.len(), 2);
    assert_eq!(
        child.indexes.values().filter(|index| index.proven).count(),
        1
    );
}

#[test]
fn proof_absent_view_cannot_move_indexes() {
    let state = replay("proof_absent.sql");
    assert!(state.relation("archive", "jobs").unwrap().indexes["jobs_idx"].proven);
}

#[test]
fn proof_incoming_partition_references() {
    let state = replay("proof_incoming.sql");
    let gaps = state
        .opaque_statements
        .iter()
        .filter(|gap| gap.target.as_ref().is_some_and(|(_, name)| name == "both"));
    assert_eq!(gaps.count(), 1);
    assert!(!state
        .relation("public", "both")
        .unwrap()
        .coverage
        .constraints
        .is_proven());
    assert!(state
        .relation("public", "control")
        .unwrap()
        .coverage
        .constraints
        .is_proven());
}

#[test]
fn proof_relocated_array_can_lose_its_collision_digits() {
    use no_mistakes_postgres_sql::schema_state::may_name_generated_array;
    let name = "a".repeat(59);
    assert!(may_name_generated_array(&format!("___{name}_"), &name));
    assert!(!may_name_generated_array(&format!("__{name}_"), &name));
    assert!(!may_name_generated_array(&format!("_{name}_0"), &name));
}

#[test]
fn proof_conditional_domain_exposes_fallback_enum_to_cascade() {
    let state = replay("proof_enum_fallback.sql");
    let view = state
        .relation("public", "report")
        .unwrap()
        .view
        .as_ref()
        .unwrap();
    assert!(!view.has_proven_presence());
}

#[test]
fn proof_sequence_recreation_does_not_prove_old_metadata() {
    let state = replay("proof_sequence_recreation.sql");
    let sequence = &state.sequences[&("public".into(), "item_seq".into())];
    assert!(sequence.comment.is_none());
    assert!(sequence.comment_provenance.is_none());
    assert!(sequence.owned_by.is_none());
}

#[test]
fn proof_sequence_both_owners_dropped() {
    let state = replay("proof_sequence_owners.sql");
    let lookup = state.relation("public", "lookup").unwrap();
    assert!(!state
        .sequences
        .contains_key(&("public".into(), "owned_seq".into())));
    assert!(lookup.indexes["owned_seq"].proven);
}

#[test]
fn proof_sequence_competition_preserves_feasible_dependents() {
    let state = replay("proof_sequence_competition.sql");
    assert!(state
        .relation("public", "account_links")
        .unwrap()
        .coverage
        .constraints
        .is_proven());
    for name in ["child", "single_child"] {
        let relation = state.relation("public", name).unwrap();
        assert!(relation.coverage.primary_key_proven(), "{name}");
    }
    assert!(!state
        .relation("public", "single_child")
        .unwrap()
        .coverage
        .constraints
        .is_proven());
    assert!(state
        .sequences
        .contains_key(&("app".into(), "view_name".into())));
    assert!(!state
        .relation("public", "child")
        .unwrap()
        .coverage
        .constraints
        .is_proven());
    assert!(state
        .relation("public", "other_child")
        .unwrap()
        .coverage
        .constraints
        .is_proven());
}

#[test]
fn proof_sequence_cascade_follows_only_feasible_keys() {
    let state = replay("proof_sequence_cascade.sql");
    let child = state.relation("archive", "tasks_child").unwrap();
    assert!(!child.coverage.non_primary_constraints_proven());
    assert!(state.relation("public", "replacement").is_some());
    for (name, proven) in [
        ("uses_primary", true),
        ("uses_leaf", false),
        ("uses_untracked", false),
    ] {
        let relation = state.relation("public", name).unwrap();
        assert_eq!(
            relation.coverage.non_primary_constraints_proven(),
            proven,
            "{name}"
        );
    }
}
