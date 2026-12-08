use super::{fixture_dir, load_sql_files};
use no_mistakes_postgres_sql::{SchemaCoverageCategory as Cat, SchemaState};

fn replay(file: &str) -> SchemaState {
    let loaded = load_sql_files(&fixture_dir("review-5688-followups"), &[file]);
    SchemaState::from_named_files(&[(&loaded[0].0, &loaded[0].1)])
}

#[test]
fn qualified_builtin_types_normalize_and_default_opclasses_preserve_ordering() {
    let state = replay("qualified-builtin-types-and-opclasses.sql");
    assert!(
        state.opaque_statements.is_empty(),
        "{:#?}",
        state.opaque_statements
    );
    let qualified = state.relation("app_diff_5688", "qualified_types").unwrap();
    let unqualified = state
        .relation("app_diff_5688", "unqualified_types")
        .unwrap();
    for name in [
        "id",
        "big_id",
        "small_id",
        "active",
        "ratio",
        "score",
        "label",
        "code",
        "fixed_code",
        "amount",
        "precise_amount",
        "created_at",
        "recorded_at",
        "open_at",
        "tz_open_at",
        "external_id",
        "bits",
        "varbits",
        "tags",
        "status",
    ] {
        let q = qualified.columns.iter().find(|c| c.name == name).unwrap();
        let u = unqualified.columns.iter().find(|c| c.name == name).unwrap();
        assert_eq!(q.data_type, u.data_type, "column {name}");
    }
    let raw_bpchar = qualified
        .columns
        .iter()
        .find(|c| c.name == "raw_bpchar")
        .unwrap();
    assert_eq!(raw_bpchar.data_type, "bpchar");
    let internal_tags = qualified
        .columns
        .iter()
        .find(|c| c.name == "internal_tags")
        .unwrap();
    assert_eq!(internal_tags.data_type, "integer[]");
    let status = qualified
        .columns
        .iter()
        .find(|c| c.name == "status")
        .unwrap();
    assert_eq!(status.data_type, "app_diff_5688.order_status");

    assert!(qualified.indexes["qualified_types_id_default_opclass_idx"].keys[0].ordering_supported);
    assert!(
        qualified.indexes["qualified_types_code_default_opclass_idx"].keys[0].ordering_supported
    );
    assert!(
        qualified.indexes["qualified_types_status_default_opclass_idx"].keys[0].ordering_supported
    );
    assert!(
        qualified.indexes["qualified_types_tags_default_opclass_idx"].keys[0].ordering_supported
    );
    assert!(
        !qualified.indexes["qualified_types_label_pattern_opclass_idx"].keys[0].ordering_supported
    );
    assert!(
        !qualified.indexes["qualified_types_code_varchar_opclass_idx"].keys[0].ordering_supported
    );
}

#[test]
fn multiline_constraint_provenance_identifies_constraint_tokens() {
    let state = replay("multiline-constraint-provenance.sql");
    assert!(state.opaque_statements.is_empty());
    let metrics = state.relation("public", "metrics").unwrap();
    assert_eq!(metrics.primary_key.as_ref().unwrap().provenance.line, 7);
    assert_eq!(metrics.indexes["metrics_pkey"].provenance.line, 7);
    assert_eq!(
        metrics.foreign_keys["metrics_parent_id_fkey"]
            .provenance
            .line,
        9
    );
    assert_eq!(
        metrics.check_constraints["metrics_amount_check"]
            .provenance
            .line,
        11
    );
    assert_eq!(
        metrics.check_constraints["score_nonneg"].provenance.line,
        16
    );
    assert_eq!(
        metrics.unique_constraints["metrics_code_key"]
            .provenance
            .line,
        18
    );
    assert_eq!(
        metrics.unique_constraints["price_unique"].provenance.line,
        21
    );
    assert_eq!(
        metrics.check_constraints["metrics_balance_check"]
            .provenance
            .line,
        23
    );
    assert_eq!(
        metrics.check_constraints["metrics_amount_check1"]
            .provenance
            .line,
        26
    );

    let orders = state.relation("public", "orders").unwrap();
    assert_eq!(orders.primary_key.as_ref().unwrap().provenance.line, 35);
    assert_eq!(orders.indexes["orders_pkey"].provenance.line, 35);
    assert_eq!(
        orders.unique_constraints["orders_parent_id_order_no_key"]
            .provenance
            .line,
        39
    );
    assert_eq!(
        orders.foreign_keys["orders_parent_id_fkey"].provenance.line,
        43
    );
    assert_eq!(
        orders.check_constraints["orders_positive_no"]
            .provenance
            .line,
        49
    );
}

#[test]
fn unresolved_index_and_alter_targets_record_uncertainty_while_if_exists_noop_stays_clean() {
    let unresolved = replay("unresolved-targets.sql");
    assert!(unresolved
        .relation("public", "local_tbl")
        .unwrap()
        .coverage
        .all_proven());
    assert!(unresolved.opaque_statements.iter().any(|stmt| {
        stmt.line == 6
            && stmt.target == Some(("public".into(), "external_tbl".into()))
            && stmt.categories == [Cat::Indexes]
    }));
    assert!(unresolved.opaque_statements.iter().any(|stmt| {
        stmt.line == 7
            && stmt.target == Some(("public".into(), "external_tbl".into()))
            && stmt.categories == [Cat::Columns]
    }));
    assert!(unresolved.opaque_statements.iter().any(|stmt| {
        stmt.line == 8
            && stmt.target == Some(("public".into(), "external_tbl".into()))
            && stmt.categories == [Cat::Constraints]
    }));
    assert!(unresolved.opaque_statements.iter().any(|stmt| {
        stmt.line == 9
            && stmt.target == Some(("public".into(), "external_tbl".into()))
            && stmt.categories == [Cat::Columns, Cat::Constraints, Cat::Indexes]
    }));
    assert!(unresolved.opaque_statements.iter().any(|stmt| {
        stmt.line == 10
            && stmt.target == Some(("public".into(), "external_tbl".into()))
            && stmt.categories == [Cat::Constraints, Cat::Indexes]
    }));

    let noop = replay("conditional-alter-noop.sql");
    assert!(
        noop.opaque_statements.is_empty(),
        "{:#?}",
        noop.opaque_statements
    );
    assert!(noop
        .relation("public", "local_tbl")
        .unwrap()
        .coverage
        .all_proven());
}

#[test]
fn nested_search_path_mutations_withhold_unqualified_proof() {
    let state = replay("nested-search-path.sql");
    assert!(state
        .relation("public", "shadowed_after_coalesce")
        .is_none());
    assert!(state.relation("public", "after_restore").is_some());
    assert!(state.relation("public", "shadowed_after_where").is_none());
    assert!(state.relation("public", "shadowed_after_cte").is_none());
    assert!(!state
        .relation("public", "existing_tbl")
        .unwrap()
        .coverage
        .columns
        .is_proven());
}

#[test]
fn conditional_table_creation_after_opaque_ddl_withholds_unproven_definition() {
    let state = replay("conditional-create-after-opaque.sql");
    assert!(state.relation("public", "accounts").is_none());
    assert!(state.opaque_statements.iter().any(|stmt| {
        stmt.line == 9 && stmt.target == Some(("public".into(), "accounts".into()))
    }));
    let recreated = state.relation("public", "recreated").unwrap();
    assert!(recreated.coverage.all_proven());
    assert!(recreated.primary_key.is_some());
}

#[test]
fn populated_schema_state_round_trips_through_json() {
    let state = replay("populated-json-roundtrip.sql");
    assert!(!state.relations.is_empty());
    assert!(!state.dropped_tables.is_empty());
    assert!(!state.sequences.is_empty());
    assert!(!state.functions.is_empty());
    assert!(!state.enums.is_empty());
    let json = serde_json::to_string(&state).expect("populated SchemaState serializes to JSON");
    let decoded: SchemaState =
        serde_json::from_str(&json).expect("populated SchemaState deserializes from JSON");
    assert_eq!(decoded, state);
}

#[test]
fn indexed_descendants_and_occupied_names_stay_consistent_across_mutations() {
    let state = replay("descendant-and-occupied-names.sql");
    assert!(state.opaque_statements.is_empty());
    assert!(state.relation("public", "events_p2").is_none());
    // Plain DROP TABLE without CASCADE drops partitions, not plain INHERITS children.
    assert!(state.relation("public", "events_inherited").is_some());
    let events = state.relation("public", "events").unwrap();
    assert!(events.indexes.contains_key("events_payload_renamed_idx"));
    assert!(!events.indexes.contains_key("events_payload_idx"));
    let users = state.relation("public", "users").unwrap();
    assert!(users.indexes.contains_key("users_email_key"));
    assert!(!users.unique_constraints.contains_key("users_email_key"));
    let users_copy = state.relation("public", "users_copy").unwrap();
    assert!(users_copy.indexes.contains_key("users_copy_pkey"));
}

#[test]
fn schema_rename_and_index_name_reuse_drop_without_owner_map_panic() {
    let state = replay("schema-rename-index-reuse.sql");
    let b = state.relation("app", "b").unwrap();
    assert!(!b.indexes.contains_key("shared_idx"));
    let a = state.relation("app", "a").unwrap();
    assert!(!a.indexes.contains_key("shared_idx"));
}

#[test]
fn select_into_with_nested_set_config_keeps_table_and_path_uncertainty() {
    let state = replay("select-into-nested-set-config.sql");
    assert!(state.relation("public", "path_log").is_some());
    assert!(state.relation("public", "later_unqualified").is_none());
}

#[test]
fn drop_schema_cascade_does_not_block_later_create_table_if_not_exists() {
    let state = replay("drop-schema-cascade-conditional-create.sql");
    let jobs = state.relation("public", "jobs").unwrap();
    assert!(jobs.primary_key.is_some());
    assert!(jobs.coverage.all_proven());
}

#[test]
fn dead_set_config_paths_do_not_hide_later_tables_while_aggregates_do() {
    let state = replay("dead-set-config-paths.sql");
    assert!(state.relation("public", "after_unused_cte").is_some());
    assert!(state
        .relation("public", "after_where_false_nested")
        .is_some());
    assert!(state.relation("public", "after_where_false_agg").is_none());
    assert!(state
        .relation("public", "after_where_false_filter_agg")
        .is_none());
    assert!(state
        .relation("public", "after_where_false_custom_agg")
        .is_none());
    assert!(state
        .relation("public", "after_where_false_unqualified_call")
        .is_none());
}

#[test]
fn conditional_table_rename_blocks_create_if_not_exists_until_dropped() {
    let state = replay("conditional-rename-blocks-create-if-not-exists.sql");
    assert!(state.relation("public", "accounts").is_none());
    assert!(state.opaque_statements.iter().any(|stmt| {
        stmt.line == 13 && stmt.target == Some(("public".into(), "accounts".into()))
    }));
    let unrelated = state.relation("public", "unrelated_tbl").unwrap();
    assert!(unrelated.primary_key.is_some());
    let reset = state.relation("public", "reset_accounts").unwrap();
    assert!(reset.primary_key.is_some());
}

#[test]
fn conditional_alter_if_exists_on_absent_table_does_not_poison_unrelated_tables() {
    let state = replay("conditional-alter-if-exists-absent.sql");
    let audit = state.relation("public", "audit").unwrap();
    assert!(audit.coverage.columns.is_proven());
    assert!(audit.coverage.constraints.is_proven());
    let jobs = state.relation("public", "jobs").unwrap();
    assert!(jobs.primary_key.is_some());
    assert!(jobs.coverage.all_proven());
}

#[test]
fn qualified_drop_clears_unknown_path_rename_ambiguity_only_for_that_schema() {
    let state = replay("unknown-path-rename-cleared-by-qualified-drop.sql");
    let jobs = state.relation("public", "jobs").unwrap();
    assert!(jobs.primary_key.is_some());
    assert!(state.relation("other", "jobs").is_none());
}

#[test]
fn unqualified_drop_does_not_clear_ambiguous_rename_absence() {
    let state = replay("unqualified-drop-does-not-clear-ambiguous-rename.sql");
    assert!(state.relation("other", "jobs").is_none());
}

#[test]
fn unknown_path_temp_rename_blocks_later_conditional_temp_create() {
    let state = replay("temp-rename-under-unknown-path-blocks-temp-create.sql");
    assert!(state.relation("pg_temp", "final_work").is_none());
    let unused = state.relation("public", "unused_target").unwrap();
    assert!(unused.primary_key.is_some());
}

#[test]
fn table_rename_displaces_stale_index_owners_without_panic() {
    let state = replay("table-rename-displaces-stale-index-owner.sql");
    let b = state.relation("app", "b").unwrap();
    assert!(b.indexes.contains_key("j"));
    assert!(!b.indexes.contains_key("i"));
    let d = state.relation("app", "d").unwrap();
    assert!(d.indexes.contains_key("shared"));
}

#[test]
fn conditional_index_blocks_later_conditional_table_create() {
    let state = replay("conditional-index-blocks-create-table-if-not-exists.sql");
    assert!(state.relation("public", "ix").is_none());
    assert!(state
        .opaque_statements
        .iter()
        .any(|stmt| { stmt.line == 13 && stmt.target == Some(("public".into(), "ix".into())) }));
}

#[test]
fn conditional_sequence_blocks_later_conditional_table_create() {
    let state = replay("conditional-sequence-blocks-create-table-if-not-exists.sql");
    assert!(state.relation("public", "seq").is_none());
}

#[test]
fn unrecoverable_create_index_blocks_later_conditional_table_create() {
    let state = replay("unrecoverable-index-blocks-create-table-if-not-exists.sql");
    assert!(state.relation("public", "ix").is_none());
}

#[test]
fn conditional_temp_create_does_not_block_next_file_persistent_create() {
    let loaded = load_sql_files(
        &fixture_dir("review-5688-followups"),
        &[
            "conditional-temp-create-keeps-persistent-create.sql",
            "conditional-temp-create-next-file.sql",
        ],
    );
    let files: Vec<_> = loaded
        .iter()
        .map(|(name, facts)| (name.as_str(), facts))
        .collect();
    let state = SchemaState::from_named_files(&files);
    assert!(
        state.relation("public", "jobs").is_some(),
        "{:#?}",
        state.opaque_statements
    );
}
