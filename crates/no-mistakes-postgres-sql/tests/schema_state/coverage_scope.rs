use super::{fixture_dir, load_sql_files};
use no_mistakes_postgres_sql::{CategoryCoverage, SchemaCoverageCategory as Cat, SchemaState};

fn replay(file: &str) -> SchemaState {
    let loaded = load_sql_files(&fixture_dir("edge-cases"), &[file]);
    SchemaState::from_named_files(&[(loaded[0].0.as_str(), &loaded[0].1)])
}

#[test]
fn unknown_search_path_blocks_unqualified_references_and_preserves_qualified_changes() {
    let state = replay("coverage_scope_unknown_path.sql");
    let observed = state
        .opaque_statements
        .iter()
        .map(|statement| {
            (
                statement.line,
                statement.target.as_ref(),
                statement.categories.as_slice(),
            )
        })
        .collect::<Vec<_>>();
    let items_target = ("public".into(), "items".into());
    assert_eq!(
        observed,
        vec![
            (8, None, Cat::ALL.as_slice()),
            (9, None, Cat::ALL.as_slice()),
            (
                10,
                Some(&items_target),
                &[Cat::Columns, Cat::Constraints, Cat::Indexes]
            ),
            (
                11,
                Some(&items_target),
                &[Cat::Columns, Cat::Constraints, Cat::Indexes]
            ),
            (12, None, Cat::ALL.as_slice()),
            (13, None, Cat::ALL.as_slice()),
            (
                14,
                None,
                &[
                    Cat::Partitions,
                    Cat::Columns,
                    Cat::Constraints,
                    Cat::Indexes,
                    Cat::Triggers,
                ],
            ),
            (15, None, &[Cat::Indexes]),
            (16, None, &[Cat::Indexes]),
            (17, None, &[Cat::Indexes, Cat::Constraints]),
            (18, None, &[Cat::Constraints, Cat::Indexes]),
            (19, None, &[Cat::Columns]),
            (20, None, &[Cat::Constraints]),
            (21, None, &[Cat::Rls]),
            (22, None, &[Cat::Rls]),
        ]
    );
    assert!(state.relation("public", "new_partition").is_none());
    assert!(state.relation("public", "inline_reference").is_none());
    let items = state.relation("public", "items").unwrap();
    assert_eq!(items.columns.len(), 1);
    assert!(items.foreign_keys.is_empty());
    assert!(!items.check_constraints["positive"].validated);
    assert_eq!(items.columns[0].comment, None);
    assert_eq!(
        items.indexes.keys().map(String::as_str).collect::<Vec<_>>(),
        ["items_id_idx"]
    );
    assert!(!state
        .sequences
        .contains_key(&("public".into(), "new_seq".into())));

    let qualified = state.relation("public", "proven_table").unwrap();
    assert!(qualified.coverage.all_proven());
    assert_eq!(qualified.foreign_keys.len(), 3);
    assert_eq!(qualified.columns[1].comment.as_deref(), Some("qualified"));
    for (sequence, column) in [("proven_seq", "id"), ("existing_seq", "proven_id")] {
        assert_eq!(
            state.sequences[&("public".into(), sequence.into())].owned_by,
            Some(("public".into(), "proven_table".into(), column.into()))
        );
    }
}

#[test]
fn recognized_unsupported_ddl_invalidates_only_its_schema_categories() {
    let file = "coverage_scope_unsupported.sql";
    let state = replay(file);
    let observed = state
        .opaque_statements
        .iter()
        .map(|statement| {
            (
                statement.line,
                statement.target.as_ref(),
                statement.categories.as_slice(),
            )
        })
        .collect::<Vec<_>>();
    assert_eq!(
        observed,
        vec![
            (3, None, &[Cat::Indexes][..]),
            (4, None, Cat::ALL.as_slice()),
        ]
    );
    for (category, first_line) in [
        (Cat::Indexes, 3),
        (Cat::Triggers, 4),
        (Cat::Rls, 4),
        (Cat::Columns, 4),
    ] {
        assert!(matches!(
            state.coverage("public", "items", category),
            Some(CategoryCoverage::Unknown { file: source, line, .. })
                if source == file && *line == first_line
        ));
    }
    assert!(state
        .relation("public", "later")
        .unwrap()
        .coverage
        .all_proven());
}

#[test]
fn local_path_changes_apply_only_inside_explicit_and_chained_transactions() {
    let state = replay("coverage_scope_local_path.sql");
    assert!(state.opaque_statements.is_empty());
    let observed = state
        .relations
        .keys()
        .map(|(schema, name)| (schema.as_str(), name.as_str()))
        .collect::<Vec<_>>();
    assert_eq!(
        observed,
        [
            ("app", "after_chained_transaction"),
            ("app", "after_local_set"),
            ("app", "after_local_set_config"),
            ("public", "during_chained_transaction"),
            ("public", "during_transaction"),
        ]
    );
}

#[test]
fn comments_on_unavailable_targets_preserve_the_modeled_relation() {
    let state = replay("coverage_scope_external_targets.sql");
    assert!(state.opaque_statements.is_empty());
    assert!(state.relation("public", "external_items").is_none());

    let items = state.relation("public", "items").unwrap();
    assert!(items.coverage.all_proven());
    assert_eq!(items.comment.as_deref(), Some("table information"));
    assert_eq!(items.columns.len(), 1);
    assert_eq!(items.columns[0].name, "id");
    assert_eq!(
        items.columns[0].comment.as_deref(),
        Some("column information")
    );
}

#[test]
fn replay_limits_unsupported_trigger_and_policy_recovery_to_their_categories() {
    use no_mistakes_postgres_sql::{extract_migration_facts, SqlUnanalyzableStatement};

    let file = "coverage_scope_recovered_metadata.sql";
    let source = std::fs::read_to_string(fixture_dir("edge-cases").join(file)).unwrap();
    let (table_sql, recovered_sql) = source.split_once('\n').unwrap();
    let mut extracted = extract_migration_facts(table_sql);
    let mut facts = extracted
        .ddl_projection
        .take()
        .map_or(extracted, |ddl| *ddl);
    // sqlparser handles these forms today. Supply recovery records at the replay boundary.
    facts
        .unanalyzable_statements
        .extend(
            recovered_sql
                .lines()
                .enumerate()
                .map(|(ordinal, sql)| SqlUnanalyzableStatement {
                    line: ordinal + 2,
                    error_line: None,
                    column: 1,
                    head: sql.to_owned(),
                    ratchet_text: sql.to_owned(),
                    valid_unsupported: true,
                    procedural_body: false,
                    source_order: vec![ordinal + 1],
                    insert_keyword_count: 0,
                    recovered_insert_count: 0,
                    has_top_level_not_exists: false,
                    schema_unanalyzable: true,
                    statement_unanalyzable: true,
                    cascade_drop: false,
                }),
        );

    let state = SchemaState::from_named_files(&[(file, &facts)]);
    let coverage = &state.relation("public", "items").unwrap().coverage;
    for (category, line) in [(Cat::Triggers, 2), (Cat::Rls, 3)] {
        assert!(matches!(
            coverage.category(category),
            CategoryCoverage::Unknown { file: source, line: origin, .. }
                if source == file && *origin == line
        ));
    }
    for category in [
        Cat::Columns,
        Cat::Constraints,
        Cat::Indexes,
        Cat::Partitions,
    ] {
        assert_eq!(coverage.category(category), &CategoryCoverage::Proven);
    }
}

#[test]
fn unresolved_reference_marks_the_qualified_alter_target_only() {
    let state = replay("foreign-key-unknown-path.sql");
    assert!(!state
        .relation("public", "source")
        .unwrap()
        .coverage
        .constraints
        .is_proven());
    assert!(state
        .relation("public", "unrelated")
        .unwrap()
        .coverage
        .all_proven());
}

#[test]
fn restriction_directive_preserves_same_line_transactions_and_following_settings() {
    let file = "restrict-transaction.sql";
    let files = load_sql_files(&fixture_dir("edge-cases"), &[file]);
    let facts = &files[0].1;
    assert!(facts
        .ddl_facts()
        .setting_uses
        .iter()
        .any(|setting| { setting.name == "statement_timeout" && setting.line == 4 }));
    let state = SchemaState::from_named_files(&[(file, facts)]);
    assert!(state.relation("public", "rolled_back").is_none());
    assert!(state.relation("public", "retained").is_some());
}

#[test]
fn skipped_create_under_unknown_path_blocks_later_conditional_create() {
    let state = replay("skipped_create_if_not_exists.sql");
    assert!(state.relation("public", "unknown_shadow").is_none());
    assert!(state
        .relation("public", "other_table")
        .unwrap()
        .coverage
        .all_proven());
    assert!(!state
        .relation("public", "stable")
        .unwrap()
        .coverage
        .columns
        .is_proven());
    assert!(state
        .opaque_statements
        .iter()
        .any(|item| item.target == Some(("public".into(), "unknown_shadow".into()))));
}

#[test]
fn set_local_inside_do_applies_within_do_and_resets_afterwards() {
    let state = replay("do_local_search_path.sql");
    assert!(state.relation("billing", "inside_do").is_some());
    assert!(state.relation("public", "inside_do").is_none());
    assert!(state.relation("public", "after_do").is_some());
    assert!(state.relation("billing", "inside_tx_after_do").is_some());
    assert!(state.relation("public", "after_tx").is_some());
}

#[test]
fn conditional_direct_ddl_in_do_invalidates_targeted_constraints() {
    let state = replay("conditional_do_direct_ddl.sql");
    assert!(!state
        .coverage("public", "items", Cat::Constraints)
        .unwrap()
        .is_proven());
    assert!(!state
        .coverage("public", "items", Cat::Indexes)
        .unwrap()
        .is_proven());
}

#[test]
fn on_commit_drop_temp_tables_expire_on_commit_and_implicit_tx() {
    let state = replay("temp_on_commit_drop.sql");
    assert!(state.relation("pg_temp", "items").is_none());
    assert!(state.relation("pg_temp", "ephemeral_stmt").is_none());
    let public_items = state.relation("public", "items").unwrap();
    assert!(public_items.columns.iter().any(|col| col.name == "label"));
}

#[test]
fn existing_views_block_conditional_create_table_if_not_exists() {
    let state = replay("view_blocks_conditional_create.sql");
    assert!(state.relation("public", "items").is_none());
    assert!(state
        .relation("public", "replaceable")
        .is_some_and(|rel| rel.primary_key.is_some()));
}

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
