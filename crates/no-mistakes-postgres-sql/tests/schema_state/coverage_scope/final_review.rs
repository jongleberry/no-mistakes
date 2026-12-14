use super::replay;
use no_mistakes_postgres_sql::{SchemaCoverageCategory as Cat, SchemaState};

#[test]
fn rollback_events_restore_state_snapshot_and_support_chaining() {
    use no_mistakes_postgres_sql::{
        extract_migration_facts, SqlSchemaEventKind, SqlSchemaFileFacts,
    };

    let rb_facts = extract_migration_facts("ROLLBACK; ROLLBACK AND CHAIN;");
    assert_eq!(
        rb_facts
            .schema_events
            .iter()
            .map(|e| &e.kind)
            .collect::<Vec<_>>(),
        vec![
            &SqlSchemaEventKind::RollbackTransaction { chain: false },
            &SqlSchemaEventKind::RollbackTransaction { chain: true },
        ]
    );

    let mut scripted = extract_migration_facts(
        "CREATE TABLE keep (id integer PRIMARY KEY);
         BEGIN;
         SET search_path = rolled_sp;
         CREATE TABLE rolled_back (id integer PRIMARY KEY);
         COMMIT;
         BEGIN;
         CREATE TABLE tx1_dropped (id integer PRIMARY KEY);
         COMMIT AND CHAIN;
         CREATE TABLE tx2_kept (id integer PRIMARY KEY);
         COMMIT;",
    );
    scripted.schema_events[4].kind = SqlSchemaEventKind::RollbackTransaction { chain: false };
    scripted.schema_events[7].kind = SqlSchemaEventKind::RollbackTransaction { chain: true };
    let facts: SqlSchemaFileFacts = scripted;
    let state = SchemaState::from_named_files(&[("rollback.sql", &facts)]);

    assert!(state.relation("public", "keep").is_some());
    assert!(state.relation("rolled_sp", "rolled_back").is_none());
    assert!(state.relation("public", "rolled_back").is_none());
    assert!(state.relation("public", "tx1_dropped").is_none());
    assert!(state.relation("public", "tx2_kept").is_some());
    assert_eq!(state.search_path, vec!["public".to_string()]);
}

#[test]
fn alter_schema_rename_marks_existing_relations_unknown() {
    let state = replay("alter_schema_rename.sql");
    assert!(state
        .opaque_statements
        .iter()
        .any(|stmt| stmt.reason.contains("ALTER SCHEMA")));
    for category in Cat::ALL {
        assert!(
            !state
                .coverage("app", "items", category)
                .unwrap()
                .is_proven(),
            "expected {category:?} to be unknown after ALTER SCHEMA RENAME"
        );
    }
}

#[test]
fn non_temporary_creation_schema_skips_pg_temp() {
    let state = replay("final_review_regressions.sql");
    assert!(state.relation("pg_temp", "non_temp_in_app").is_none());
    assert!(state
        .relation("app", "non_temp_in_app")
        .is_some_and(|rel| !rel.temporary));
    assert!(state.relation("pg_temp", "non_temp_fallback").is_none());
    assert!(state
        .relation("public", "non_temp_fallback")
        .is_some_and(|rel| !rel.temporary));
    assert!(state.relation("app", "rolled_back_in_do").is_none());
    assert!(state.relation("app", "after_do_rollback").is_none());
    assert!(state.relation("public", "after_do_rollback").is_some());
}

#[test]
fn candidate_view_drop_from_regclass_and_conditional_view_rename_regressions() {
    let state = replay("view_quick_win_regressions.sql");
    let v = state
        .relation("public", "v")
        .expect("recreated view public.v");
    assert_eq!(
        v.view.as_ref().map(|view| view.definition.as_str()),
        Some("SELECT 2 AS y")
    );
    assert!(
        state.relation("public", "sizes").is_none(),
        "FROM pg_catalog.pg_relation_size('public.t') view should drop with CASCADE"
    );
    let holder = state
        .relation("public", "holder")
        .expect("public.holder survives");
    assert!(!holder.coverage.columns.is_proven());
}

#[test]
fn devin_cascade_cycle_definite_drop_and_regclass_sequence_shadow_regressions() {
    let state = replay("view_devin_cascade_and_regclass_regressions.sql");
    let cycle_v = state
        .relation("public", "cycle_v")
        .expect("cycle_v uncertain not deleted");
    assert!(!cycle_v.view.as_ref().unwrap().has_proven_definition());
    let overload = state
        .functions
        .iter()
        .find(|(key, _)| key.name == "cycle_f" && !key.argument_types.is_empty())
        .map(|(_, function)| function)
        .expect("cycle_f(cycle_v) overload survives");
    assert!(!overload.has_proven_identity());

    assert!(
        state.functions.keys().all(|key| key.name != "consumer"),
        "definite exact_v drop should delete consumer even with candidate cand_v"
    );
    assert!(
        state.relation("public", "seq_sizes").is_some(),
        "sequence first.target shadows second.target for FROM regclass('target')"
    );
}

#[test]
fn do_loops_and_conditional_transaction_boundaries_preserve_uncertainty() {
    let state = replay("do_transaction_boundaries.sql");
    for surviving_possible in [
        "loop_range",
        "loop_cond_range",
        "drop_before_commit_range",
        "cond_rb_chunk_range",
        "cond_rb_inline_range",
    ] {
        let relation = state
            .relation("public", surviving_possible)
            .unwrap_or_else(|| panic!("{surviving_possible} should remain possibly present"));
        assert!(
            relation.may_be_absent(),
            "{surviving_possible} should be marked may_be_absent"
        );
    }
    for rolled_back in ["post_loop_rolled_back", "post_cond_loop_dropped"] {
        assert!(
            state.relation("public", rolled_back).is_none(),
            "{rolled_back} should be rolled back after loop"
        );
    }
}

#[test]
fn do_commit_before_conditional_rollback_and_variable_assignments_stay_accurate() {
    let state = replay("do_txn_commit_and_var_assignment.sql");
    for proven in ["orders", "audit_log"] {
        let relation = state
            .relation("public", proven)
            .unwrap_or_else(|| panic!("{proven} should survive"));
        assert!(!relation.may_be_absent(), "{proven} should not be absent");
        assert!(
            relation.coverage.columns.is_proven(),
            "{proven} columns should remain proven"
        );
    }
    assert!(
        state.relation("public", "events_2026").is_none(),
        "events_2026 should be definitely dropped despite rollback := true assignment"
    );
    assert!(state
        .dropped_tables
        .contains_key(&("public".into(), "events_2026".into())));
}

#[test]
fn nested_begin_commit_and_continue_commit_loop_preserve_uncertainty() {
    let state = replay("do_txn_nested_begin_and_continue_loop.sql");
    let range_part = state
        .relation("public", "range_part")
        .expect("range_part must survive conditional drop after nested BEGIN COMMIT");
    assert!(!range_part.coverage.columns.is_proven());
    assert!(!state
        .dropped_tables
        .contains_key(&("public".into(), "range_part".into())));

    let loop_kept = state
        .relation("public", "loop_kept")
        .expect("loop_kept created before COMMIT + CONTINUE must remain possible after ROLLBACK");
    assert!(loop_kept.may_be_absent());
}

#[test]
fn loop_exit_drops_post_commit_partitions_on_rollback_while_continue_preserves_them() {
    let state = replay("do_txn_loop_commit_exit_vs_continue.sql");
    assert!(
        state.relation("public", "p_exit").is_none(),
        "p_exit created after COMMIT before unconditional EXIT must drop on ROLLBACK"
    );
    assert!(
        state
            .relation("public", "p_sibling_handler_after_exit")
            .is_none(),
        "sibling EXCEPTION handler at same stack depth must not revive exited loop"
    );
    assert!(
        state.relation("public", "p_handler_unreachable").is_none(),
        "EXCEPTION handler after immediate unconditional EXIT must stay unreachable"
    );
    let parent = state
        .relation("public", "exit_only_parent")
        .expect("exit_only_parent must exist");
    assert!(!state.has_descendants("public", "exit_only_parent"));
    assert!(parent.coverage.partitions.is_proven());

    for surviving in [
        "p_continue",
        "p_cond_continue_exit",
        "p_exception_bypass_exit",
        "p_handler_reachable",
        "p_handler_notice",
        "p_handler_guard",
    ] {
        let part = state
            .relation("public", surviving)
            .unwrap_or_else(|| panic!("{surviving} must survive ROLLBACK as possible partition"));
        assert!(part.may_be_absent(), "{surviving} should be may_be_absent");
    }
}

#[test]
fn possibly_rolled_back_cascade_drop_invalidates_referencing_fk_while_retaining_it() {
    let state = replay("do_txn_possible_cascade_drop_fk.sql");
    let p = state
        .relation("public", "p")
        .expect("p must remain present");
    assert!(p.may_be_absent());

    let c = state
        .relation("public", "c")
        .expect("c must remain present");
    assert!(c.coverage.primary_key_proven());
    assert!(!c.coverage.non_primary_constraints_proven());
    assert_eq!(c.foreign_keys.len(), 1);
    assert!(c.coverage.columns.is_proven());

    let c_dom_pk = state
        .relation("public", "c_dom_pk")
        .expect("c_dom_pk must remain present");
    assert!(c_dom_pk.coverage.primary_key_proven());
    assert!(!c_dom_pk.coverage.non_primary_constraints_proven());
    assert!(c_dom_pk.coverage.columns.is_proven());
    assert_eq!(c_dom_pk.foreign_keys.len(), 1);

    let c_row_dom_pk = state
        .relation("public", "c_row_dom_pk")
        .expect("c_row_dom_pk must remain present");
    assert!(!c_row_dom_pk.coverage.primary_key_proven());
    assert!(!c_row_dom_pk.coverage.non_primary_constraints_proven());
    assert!(!c_row_dom_pk.coverage.columns.is_proven());

    let c_row_pk = state
        .relation("public", "c_row_pk")
        .expect("c_row_pk must remain present");
    assert!(!c_row_pk.coverage.primary_key_proven());
    assert!(!c_row_pk.coverage.non_primary_constraints_proven());
    assert!(!c_row_pk.coverage.columns.is_proven());
    assert_eq!(c_row_pk.foreign_keys.len(), 1);

    let events_builtin_date = state
        .relation("public", "events_builtin_date")
        .expect("events_builtin_date must remain present");
    assert!(events_builtin_date.coverage.primary_key_proven());
    assert!(!events_builtin_date
        .coverage
        .non_primary_constraints_proven());
    assert!(events_builtin_date.coverage.columns.is_proven());

    let events_plain_date = state
        .relation("public", "events_plain_date")
        .expect("events_plain_date must remain present");
    assert!(events_plain_date.coverage.columns.is_proven());
    assert!(events_plain_date.coverage.constraints.is_proven());
    assert!(events_plain_date.coverage.indexes.is_proven());

    let events_row_date = state
        .relation("public", "events_row_date")
        .expect("events_row_date must remain present");
    assert!(!events_row_date.coverage.columns.is_proven());
    assert!(!events_row_date.coverage.constraints.is_proven());
    assert!(!events_row_date.coverage.primary_key_proven());

    let c_restrict = state
        .relation("public", "c_restrict")
        .expect("c_restrict must remain present");
    assert!(c_restrict.coverage.constraints.is_proven());
    assert_eq!(c_restrict.foreign_keys.len(), 1);

    let unrelated = state
        .relation("public", "unrelated")
        .expect("unrelated must remain present");
    assert!(unrelated.coverage.constraints.is_proven());

    let unknown_state = replay("do_txn_possible_cascade_drop_unknown.sql");
    let c_ext = unknown_state
        .relation("public", "c_ext")
        .expect("c_ext must remain present");
    assert!(!c_ext.coverage.constraints.is_proven());
    assert_eq!(c_ext.foreign_keys.len(), 1);

    let noop_state = replay("do_txn_possible_cascade_drop_fresh_schema_noop.sql");
    let accounts = noop_state
        .relation("public", "accounts")
        .expect("accounts must remain present");
    assert!(accounts.coverage.columns.is_proven());
    assert!(accounts.coverage.constraints.is_proven());
}
