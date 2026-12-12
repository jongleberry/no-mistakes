#[test]
fn conditional_view_moves_withhold_generated_partition_index_names() {
    let state = replay("view_move_partition_index.sql");
    assert!(state.relation("app", "events").unwrap().indexes["events_id_idx"].proven);
    for name in ["events_2026", "events_leaf"] {
        let relation = state.relation("archive", name).unwrap();
        assert!(!relation.coverage.indexes.is_proven(), "{name}");
        assert!(relation.indexes.is_empty(), "{name}");
    }
}

#[test]
fn conditional_view_moves_withhold_ambiguous_partition_key_attachments() {
    let state = replay("view_move_partition_primary_key.sql");
    for name in ["jobs", "tasks"] {
        let parent = state.relation("archive", name).unwrap();
        assert_eq!(parent.primary_key.as_ref().unwrap().columns, ["id"]);
        assert!(parent.indexes.is_empty(), "{name}");
    }
    for name in [
        "jobs_default",
        "tasks_default",
        "tasks_future",
        "tasks_future_leaf",
    ] {
        let child = state.relation("archive", name).unwrap();
        assert!(!child.coverage.constraints.is_proven(), "{name}");
        assert!(!child.coverage.indexes.is_proven(), "{name}");
        assert!(!child.columns[0].nullable, "{name}");
    }
    let control = state.relation("archive", "controls_default").unwrap();
    assert_eq!(control.primary_key.as_ref().unwrap().columns, ["id"]);
    assert!(control.coverage.constraints.is_proven());
}

#[test]
fn view_moves_preserve_evidence_for_rename_and_ambiguous_cascade() {
    let state = replay("view_move_key_mutations.sql");
    let renamed = state.relation("archive", "renamed_jobs").unwrap();
    assert_eq!(
        renamed.primary_key.as_ref().unwrap().name,
        "renamed_jobs_primary"
    );
    assert!(renamed.coverage.constraints.is_proven());

    for table in ["dropped_jobs", "job_refs"] {
        let relation = state.relation("archive", table).unwrap();
        assert!(!relation.coverage.constraints.is_proven(), "{table}");
    }

    let dropped = state.relation("archive", "dropped_jobs").unwrap();
    assert!(!dropped.coverage.columns.is_proven());

    assert!(state.has_possible_view_moves(Some("reporting")));
    assert!(state.relation("reporting", "daily_summary").is_none());
}

#[test]
fn conditional_view_moves_leave_unqualified_index_drops_uncertain() {
    let state = replay("view_move_index_drops.sql");
    let table = state.relation("app", "jobs").unwrap();
    assert!(!table.coverage.indexes.is_proven());
    assert!(!table.indexes["jobs_idx"].proven);
}

#[test]
fn qualified_index_drops_clear_possible_moved_index_names() {
    let state = replay("view_move_index_drops.sql");
    let table = state.relation("archive", "jobs").unwrap();
    assert!(table.coverage.indexes.is_proven());
    assert!(table.indexes["replacement_idx"].proven);
}

#[test]
fn conditional_view_moves_do_not_end_domain_fallback_search() {
    let state = replay("domain_view_fallback_identity.sql");
    for (name, proven) in [("packages", false), ("crates", false), ("shipments", true)] {
        let table = state.relation("public", name).unwrap();
        assert_eq!(table.coverage.columns.is_proven(), proven, "{name}");
        assert_eq!(table.columns.len(), 2, "{name}");
    }
}

#[test]
fn conditional_domain_shadow_leaves_later_cascade_uncertain() {
    let state = replay("domain_conditional_base_shadow.sql");
    for table in ["orders", "packages"] {
        let relation = state.relation("public", table).unwrap();
        assert_eq!(relation.columns.len(), 2, "{table}");
        assert!(!relation.coverage.columns.is_proven(), "{table}");
    }
    assert!(state
        .relation("public", "unrelated")
        .unwrap()
        .coverage
        .columns
        .is_proven());
}

#[test]
fn explicit_domain_drop_after_possible_cascade_removes_qualified_columns() {
    let state = replay("domain_drop_after_possible_array_cascade.sql");
    let relation = state.relation("public", "orders").unwrap();
    assert!(relation.coverage.all_proven());
    assert_eq!(relation.columns.len(), 1);
    assert_eq!(relation.columns[0].name, "id");
    let bare = state.relation("public", "bare_orders").unwrap();
    assert!(!bare.coverage.columns.is_proven());
    assert_eq!(bare.columns.len(), 2);
}

#[test]
fn domain_array_cascade_uses_the_column_declaration_search_path() {
    let state = replay("domain_array_cascade_declaration_path.sql");
    let audit = state.relation("audit", "orders").unwrap();
    assert!(audit.coverage.all_proven());
    assert_eq!(audit.columns[1].data_type, "integer[]");
    let public = state.relation("public", "orders").unwrap();
    assert!(!public.coverage.columns.is_proven());
}

#[path = "review_type_bindings.rs"]
mod review_type_bindings;

#[path = "generated_primary_names.rs"]
mod generated_primary_names;
